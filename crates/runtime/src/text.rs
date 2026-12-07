use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::cell::Cell;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::num::NonZeroUsize;
use std::ops::Deref;

// ABI: native code reads and increments `count` at offset 0 of the allocation.
// `len` UTF-8 bytes follow the header in the same allocation.
#[repr(C)]
struct Header {
    count: Cell<usize>,
    len: usize,
}

const _: () = assert!(std::mem::offset_of!(Header, count) == crate::raw::REFERENCE_COUNT_OFFSET);

// ABI: one non-zero address word; the same bits are the raw payload word.
// The address has exposed provenance because native code hands it around as an integer.
#[repr(transparent)]
pub struct Text {
    address: NonZeroUsize,
    owner: PhantomData<*const Header>,
}

fn layout(len: usize) -> Layout {
    len.checked_add(size_of::<Header>())
        .and_then(|size| Layout::from_size_align(size, align_of::<Header>()).ok())
        .expect("text length exceeds the address space")
}

impl Text {
    pub fn new(text: &str) -> Text {
        Text::concat(text, "")
    }

    pub fn concat(left: &str, right: &str) -> Text {
        let len = left.len() + right.len();
        let layout = layout(len);
        // SAFETY: the layout size is at least the header size, so it is not zero.
        let header = unsafe { alloc(layout) }.cast::<Header>();
        if header.is_null() {
            handle_alloc_error(layout);
        }
        // SAFETY: the allocation holds the header and `len` bytes and overlaps neither source.
        unsafe {
            header.write(Header {
                count: Cell::new(1),
                len,
            });
            let bytes = header.add(1).cast::<u8>();
            std::ptr::copy_nonoverlapping(left.as_ptr(), bytes, left.len());
            std::ptr::copy_nonoverlapping(right.as_ptr(), bytes.add(left.len()), right.len());
        }
        Text {
            address: NonZeroUsize::new(header.expose_provenance()).expect("allocation is not null"),
            owner: PhantomData,
        }
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        let header = self.header();
        // SAFETY: a live `Text` owns one reference, so the allocation is live. The bytes after
        // the header are the concatenation of two `str` values, so they are valid UTF-8.
        unsafe {
            let bytes = std::slice::from_raw_parts(header.add(1).cast::<u8>(), (*header).len);
            std::str::from_utf8_unchecked(bytes)
        }
    }

    pub fn ptr_eq(left: &Text, right: &Text) -> bool {
        left.address == right.address
    }

    #[inline]
    pub fn into_word(self) -> u64 {
        ManuallyDrop::new(self).address.get() as u64
    }

    /// # Safety
    /// `word` comes from `into_word` and its reference is not yet released.
    #[inline]
    pub unsafe fn from_word(word: u64) -> Text {
        Text {
            // SAFETY: `into_word` never yields zero.
            address: unsafe { NonZeroUsize::new_unchecked(word as usize) },
            owner: PhantomData,
        }
    }

    fn header(&self) -> *mut Header {
        std::ptr::with_exposed_provenance_mut(self.address.get())
    }

    fn count(&self) -> &Cell<usize> {
        // SAFETY: a live `Text` owns one reference, so the allocation is live.
        unsafe { &(*self.header()).count }
    }
}

impl Clone for Text {
    #[inline]
    fn clone(&self) -> Text {
        let count = self.count();
        count.set(
            count
                .get()
                .checked_add(1)
                .expect("reference count overflow"),
        );
        Text {
            address: self.address,
            owner: PhantomData,
        }
    }
}

impl Drop for Text {
    #[inline]
    fn drop(&mut self) {
        let count = self.count();
        let remaining = count.get() - 1;
        if remaining != 0 {
            count.set(remaining);
            return;
        }
        let header = self.header();
        // SAFETY: this was the last reference; `concat` allocated with the same layout.
        unsafe { dealloc(header.cast::<u8>(), layout((*header).len)) };
    }
}

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}
