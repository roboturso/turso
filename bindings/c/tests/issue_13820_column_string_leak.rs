//! Regression test for issue #13820.
//!
//! SQLite owns the strings that `sqlite3_column_name`, `sqlite3_column_decltype`
//! and `sqlite3_column_table_name` return. The caller must not free them, so
//! repeated calls on one statement must not keep more and more memory.
//!
//! The test counts the bytes that the test thread allocates and frees, and
//! checks that many calls on one prepared statement do not grow the heap.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::{c_char, c_int, CStr};
use std::ptr;

use turso_sqlite3::{
    sqlite3, sqlite3_close, sqlite3_column_decltype, sqlite3_column_name,
    sqlite3_column_table_name, sqlite3_exec, sqlite3_finalize, sqlite3_open, sqlite3_prepare_v2,
    sqlite3_stmt, SQLITE_OK,
};

thread_local! {
    /// Bytes that this thread allocated minus bytes that this thread freed.
    static LIVE_BYTES: Cell<isize> = const { Cell::new(0) };
}

struct CountingAllocator;

fn add_live_bytes(delta: isize) {
    // The thread-local value can be gone while the thread exits.
    let _ = LIVE_BYTES.try_with(|live| live.set(live.get() + delta));
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            add_live_bytes(layout.size() as isize);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        add_live_bytes(-(layout.size() as isize));
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = System.realloc(ptr, layout, new_size);
        if !new_ptr.is_null() {
            add_live_bytes(new_size as isize - layout.size() as isize);
        }
        new_ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

type ColumnStringFn = unsafe extern "C" fn(*mut sqlite3_stmt, c_int) -> *const c_char;

const CALLS: usize = 10_000;
/// A statement can keep a small cache of the strings. A leak of one string
/// per call keeps much more than this.
const MAX_GROWTH_BYTES: isize = 1024;

fn live_bytes_growth(column_string: ColumnStringFn, expected: [&str; 2]) -> isize {
    unsafe {
        let mut db: *mut sqlite3 = ptr::null_mut();
        assert_eq!(sqlite3_open(c":memory:".as_ptr(), &mut db), SQLITE_OK);
        assert_eq!(
            sqlite3_exec(
                db,
                c"CREATE TABLE a_fairly_long_table_name(a_fairly_long_column_name_number_one INTEGER, a_fairly_long_column_name_number_two TEXT)".as_ptr(),
                None,
                ptr::null_mut(),
                ptr::null_mut(),
            ),
            SQLITE_OK
        );
        let mut stmt: *mut sqlite3_stmt = ptr::null_mut();
        assert_eq!(
            sqlite3_prepare_v2(
                db,
                c"SELECT a_fairly_long_column_name_number_one, a_fairly_long_column_name_number_two FROM a_fairly_long_table_name".as_ptr(),
                -1,
                &mut stmt,
                ptr::null_mut(),
            ),
            SQLITE_OK
        );

        // The first calls can fill a cache. Do not count them.
        for (idx, expected) in expected.iter().enumerate() {
            let value = column_string(stmt, idx as c_int);
            assert!(!value.is_null());
            assert_eq!(CStr::from_ptr(value).to_str().unwrap(), *expected);
        }

        let before = LIVE_BYTES.with(Cell::get);
        for _ in 0..CALLS {
            assert!(!column_string(stmt, 0).is_null());
            assert!(!column_string(stmt, 1).is_null());
        }
        let growth = LIVE_BYTES.with(Cell::get) - before;

        assert_eq!(sqlite3_finalize(stmt), SQLITE_OK);
        assert_eq!(sqlite3_close(db), SQLITE_OK);
        growth
    }
}

fn assert_no_leak(name: &str, growth: isize) {
    assert!(
        growth <= MAX_GROWTH_BYTES,
        "{name} kept {growth} bytes after {CALLS} x 2 calls on one statement"
    );
}

#[test]
fn column_name_does_not_leak() {
    let growth = live_bytes_growth(
        sqlite3_column_name,
        [
            "a_fairly_long_column_name_number_one",
            "a_fairly_long_column_name_number_two",
        ],
    );
    assert_no_leak("sqlite3_column_name", growth);
}

#[test]
fn column_decltype_does_not_leak() {
    let growth = live_bytes_growth(sqlite3_column_decltype, ["INTEGER", "TEXT"]);
    assert_no_leak("sqlite3_column_decltype", growth);
}

#[test]
fn column_table_name_does_not_leak() {
    let growth = live_bytes_growth(
        sqlite3_column_table_name,
        ["a_fairly_long_table_name", "a_fairly_long_table_name"],
    );
    assert_no_leak("sqlite3_column_table_name", growth);
}
