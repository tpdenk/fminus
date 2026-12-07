use std::cell::Cell;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::num::NonZeroUsize;
use std::ops::Deref;

// ABI: native code reads and increments `count` at offset 0 of the allocation.
#[repr(C)]
struct Counted<T> {
    count: Cell<usize>,
    value: T,
}

const _: () =
    assert!(std::mem::offset_of!(Counted<()>, count) == crate::raw::REFERENCE_COUNT_OFFSET);

// ABI: one non-zero address word; the same bits are the raw payload word.
// The address has exposed provenance because native code hands it around as an integer.
#[repr(transparent)]
pub struct Shared<T> {
    address: NonZeroUsize,
    owner: PhantomData<*const Counted<T>>,
}

impl<T> Shared<T> {
    pub fn new(value: T) -> Self {
        let counted: *mut Counted<T> = Box::into_raw(Box::new(Counted {
            count: Cell::new(1),
            value,
        }));
        Shared {
            address: NonZeroUsize::new(counted.expose_provenance()).expect("Box is never null"),
            owner: PhantomData,
        }
    }

    pub fn ptr_eq(left: &Self, right: &Self) -> bool {
        left.address == right.address
    }

    pub fn into_word(self) -> u64 {
        ManuallyDrop::new(self).address.get() as u64
    }

    /// # Safety
    /// `word` comes from `into_word` and its reference is not yet released.
    pub unsafe fn from_word(word: u64) -> Self {
        Shared {
            // SAFETY: `into_word` never yields zero.
            address: unsafe { NonZeroUsize::new_unchecked(word as usize) },
            owner: PhantomData,
        }
    }

    fn pointer(&self) -> *mut Counted<T> {
        std::ptr::with_exposed_provenance_mut(self.address.get())
    }

    fn counted(&self) -> &Counted<T> {
        // SAFETY: a live `Shared` owns one reference, so the allocation is live.
        unsafe { &*self.pointer() }
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        let count = &self.counted().count;
        count.set(
            count
                .get()
                .checked_add(1)
                .expect("reference count overflow"),
        );
        Shared {
            address: self.address,
            owner: PhantomData,
        }
    }
}

impl<T> Drop for Shared<T> {
    fn drop(&mut self) {
        let count = &self.counted().count;
        let remaining = count.get() - 1;
        if remaining == 0 {
            // SAFETY: this was the last reference; `new` made the allocation with `Box`.
            drop(unsafe { Box::from_raw(self.pointer()) });
        } else {
            count.set(remaining);
        }
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.counted().value
    }
}
