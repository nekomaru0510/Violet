// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 Ryosuke Yamamoto <yama05rymy@gmail.com>

//! Spin-based synchronization primitives built only on `core::sync::atomic`.
//!
//! [`Mutex`] and [`RwLock`] busy-wait until the lock is free. They keep the
//! same method names as the `spin` crate, so code written for it only needs
//! its `use` changed.
//!
//! Neither lock disables interrupts. A trap handler that takes a lock which
//! the interrupted code on the same hart already holds will spin forever.
//! Use [`IrqMutex`] for data that trap handlers also lock.

use core::cell::UnsafeCell;
use core::fmt;
use core::hint::spin_loop;
use core::marker::PhantomData;
use core::mem::ManuallyDrop;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::arch::traits::TraitArch;
use crate::environment::Arch;

/// Mutual exclusion lock that spins while another holder has it
pub struct Mutex<T: ?Sized> {
    locked: AtomicBool,
    data: UnsafeCell<T>,
}

// The lock hands out `&mut T` to one holder at a time, so moving `T`
// between harts (Send) is all that is needed to share the Mutex.
unsafe impl<T: ?Sized + Send> Sync for Mutex<T> {}
unsafe impl<T: ?Sized + Send> Send for Mutex<T> {}

/// Proof of holding a [`Mutex`]; unlocks it when dropped
pub struct MutexGuard<'a, T: ?Sized + 'a> {
    lock: &'a Mutex<T>,
    // Makes the guard Sync only when T is Sync, as with `&mut T`
    _marker: PhantomData<&'a mut T>,
}

impl<T> Mutex<T> {
    /// Create an unlocked mutex holding `data`
    pub const fn new(data: T) -> Self {
        Mutex {
            locked: AtomicBool::new(false),
            data: UnsafeCell::new(data),
        }
    }

    /// Consume the mutex and return the data
    pub fn into_inner(self) -> T {
        self.data.into_inner()
    }
}

impl<T: ?Sized> Mutex<T> {
    /// Spin until the lock is taken
    pub fn lock(&self) -> MutexGuard<'_, T> {
        loop {
            if let Some(guard) = self.try_lock() {
                return guard;
            }
            // Wait with plain loads so the cache line is not written to
            // while another hart holds the lock
            while self.locked.load(Ordering::Relaxed) {
                spin_loop();
            }
        }
    }

    /// Take the lock if it is free, without waiting
    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        self.locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| MutexGuard {
                lock: self,
                _marker: PhantomData,
            })
    }

    /// Whether someone holds the lock now (only a hint: it may change at once)
    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::Relaxed)
    }

    /// Access the data without locking; `&mut self` proves no one else can
    pub fn get_mut(&mut self) -> &mut T {
        self.data.get_mut()
    }
}

impl<T: Default> Default for Mutex<T> {
    fn default() -> Self {
        Mutex::new(T::default())
    }
}

// Uses try_lock so that printing a held lock does not deadlock
impl<T: ?Sized + fmt::Debug> fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.try_lock() {
            Some(guard) => f.debug_struct("Mutex").field("data", &&*guard).finish(),
            None => f.write_str("Mutex { <locked> }"),
        }
    }
}

impl<'a, T: ?Sized> Deref for MutexGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

impl<'a, T: ?Sized> DerefMut for MutexGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.lock.data.get() }
    }
}

impl<'a, T: ?Sized> Drop for MutexGuard<'a, T> {
    fn drop(&mut self) {
        self.lock.locked.store(false, Ordering::Release);
    }
}

/// [`Mutex`] that also disables interrupts on this hart while it is held
///
/// A trap handler on the same hart cannot run while the lock is held, so it
/// cannot spin on a lock that the code it interrupted holds. Locking saves
/// whether interrupts were enabled, and unlocking restores that state, so
/// guards can nest.
pub struct IrqMutex<T: ?Sized> {
    inner: Mutex<T>,
}

/// Holds an [`IrqMutex`]: unlocks it, then restores interrupts, when dropped
pub struct IrqMutexGuard<'a, T: ?Sized + 'a> {
    // ManuallyDrop so Drop can unlock before restoring interrupts; fields
    // are otherwise dropped after Drop::drop returns
    guard: ManuallyDrop<MutexGuard<'a, T>>,
    irq_was_enabled: bool,
}

impl<T> IrqMutex<T> {
    pub const fn new(data: T) -> Self {
        IrqMutex { inner: Mutex::new(data) }
    }

    pub fn into_inner(self) -> T {
        self.inner.into_inner()
    }
}

impl<T: ?Sized> IrqMutex<T> {
    pub fn lock(&self) -> IrqMutexGuard<'_, T> {
        // Disable first: an interrupt after taking the lock could deadlock
        let irq_was_enabled = Arch::save_and_disable_interrupt();
        IrqMutexGuard {
            guard: ManuallyDrop::new(self.inner.lock()),
            irq_was_enabled,
        }
    }

    pub fn try_lock(&self) -> Option<IrqMutexGuard<'_, T>> {
        let irq_was_enabled = Arch::save_and_disable_interrupt();
        match self.inner.try_lock() {
            Some(guard) => Some(IrqMutexGuard {
                guard: ManuallyDrop::new(guard),
                irq_was_enabled,
            }),
            None => {
                Arch::restore_interrupt(irq_was_enabled);
                None
            }
        }
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.inner.get_mut()
    }
}

impl<T: Default> Default for IrqMutex<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: ?Sized + fmt::Debug> fmt::Debug for IrqMutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.try_lock() {
            Some(guard) => f.debug_struct("IrqMutex").field("data", &&*guard).finish(),
            None => f.write_str("IrqMutex { <locked> }"),
        }
    }
}

impl<'a, T: ?Sized> Deref for IrqMutexGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<'a, T: ?Sized> DerefMut for IrqMutexGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}

impl<'a, T: ?Sized> Drop for IrqMutexGuard<'a, T> {
    fn drop(&mut self) {
        // Unlock before interrupts can arrive again
        unsafe { ManuallyDrop::drop(&mut self.guard) };
        Arch::restore_interrupt(self.irq_was_enabled);
    }
}

/// Bit of [`RwLock::state`] set while a writer holds the lock
const WRITER: usize = 1 << (usize::BITS - 1);
/// Largest number of readers; one more would reach the WRITER bit
const MAX_READERS: usize = WRITER - 1;

/// Reader-writer lock: many readers or one writer, spinning while blocked
///
/// A writer waits until there are no readers, and new readers can keep
/// arriving meanwhile, so a writer may wait for a long time under heavy
/// read load.
pub struct RwLock<T: ?Sized> {
    /// WRITER bit, plus the number of readers in the lower bits
    state: AtomicUsize,
    data: UnsafeCell<T>,
}

// Readers share `&T` across harts (needs Sync) and a writer gets `&mut T`
// (needs Send).
unsafe impl<T: ?Sized + Send + Sync> Sync for RwLock<T> {}
unsafe impl<T: ?Sized + Send> Send for RwLock<T> {}

/// Proof of shared access to an [`RwLock`]; releases it when dropped
pub struct RwLockReadGuard<'a, T: ?Sized + 'a> {
    lock: &'a RwLock<T>,
    _marker: PhantomData<&'a T>,
}

/// Proof of exclusive access to an [`RwLock`]; releases it when dropped
pub struct RwLockWriteGuard<'a, T: ?Sized + 'a> {
    lock: &'a RwLock<T>,
    _marker: PhantomData<&'a mut T>,
}

impl<T> RwLock<T> {
    /// Create an unlocked lock holding `data`
    pub const fn new(data: T) -> Self {
        RwLock {
            state: AtomicUsize::new(0),
            data: UnsafeCell::new(data),
        }
    }

    /// Consume the lock and return the data
    pub fn into_inner(self) -> T {
        self.data.into_inner()
    }
}

impl<T: ?Sized> RwLock<T> {
    /// Spin until shared access is granted
    pub fn read(&self) -> RwLockReadGuard<'_, T> {
        loop {
            if let Some(guard) = self.try_read() {
                return guard;
            }
            spin_loop();
        }
    }

    /// Get shared access if no writer holds the lock, without waiting
    pub fn try_read(&self) -> Option<RwLockReadGuard<'_, T>> {
        let mut state = self.state.load(Ordering::Relaxed);
        // Retry only while the lock stays readable: another reader
        // changing the count must not make this fail
        while state & WRITER == 0 && state < MAX_READERS {
            match self.state.compare_exchange_weak(
                state,
                state + 1,
                Ordering::Acquire,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    return Some(RwLockReadGuard {
                        lock: self,
                        _marker: PhantomData,
                    })
                }
                Err(now) => state = now,
            }
        }
        None
    }

    /// Spin until exclusive access is granted
    pub fn write(&self) -> RwLockWriteGuard<'_, T> {
        loop {
            if let Some(guard) = self.try_write() {
                return guard;
            }
            while self.state.load(Ordering::Relaxed) != 0 {
                spin_loop();
            }
        }
    }

    /// Get exclusive access if nobody holds the lock, without waiting
    pub fn try_write(&self) -> Option<RwLockWriteGuard<'_, T>> {
        self.state
            .compare_exchange(0, WRITER, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| RwLockWriteGuard {
                lock: self,
                _marker: PhantomData,
            })
    }

    /// Access the data without locking; `&mut self` proves no one else can
    pub fn get_mut(&mut self) -> &mut T {
        self.data.get_mut()
    }
}

impl<T: Default> Default for RwLock<T> {
    fn default() -> Self {
        RwLock::new(T::default())
    }
}

// Uses try_read so that printing a write-locked lock does not deadlock
impl<T: ?Sized + fmt::Debug> fmt::Debug for RwLock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.try_read() {
            Some(guard) => f.debug_struct("RwLock").field("data", &&*guard).finish(),
            None => f.write_str("RwLock { <locked> }"),
        }
    }
}

impl<'a, T: ?Sized> Deref for RwLockReadGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

impl<'a, T: ?Sized> Drop for RwLockReadGuard<'a, T> {
    fn drop(&mut self) {
        self.lock.state.fetch_sub(1, Ordering::Release);
    }
}

impl<'a, T: ?Sized> Deref for RwLockWriteGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

impl<'a, T: ?Sized> DerefMut for RwLockWriteGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.lock.data.get() }
    }
}

impl<'a, T: ?Sized> Drop for RwLockWriteGuard<'a, T> {
    fn drop(&mut self) {
        // Readers never add themselves while WRITER is set, so the state
        // is exactly WRITER here
        self.lock.state.store(0, Ordering::Release);
    }
}

#[test_case]
pub fn test_mutex_lock_and_unlock() -> Result<(), &'static str> {
    let m = Mutex::new(1usize);
    {
        let mut g = m.lock();
        *g += 1;
        if !m.is_locked() {
            return Err("mutex not locked while guard alive");
        }
        if m.try_lock().is_some() {
            return Err("try_lock succeeded while locked");
        }
    }
    if m.is_locked() {
        return Err("mutex still locked after guard dropped");
    }
    if *m.lock() != 2 {
        return Err("value not updated through guard");
    }
    Ok(())
}

#[test_case]
pub fn test_mutex_static_and_into_inner() -> Result<(), &'static str> {
    static M: Mutex<usize> = Mutex::new(5);
    *M.lock() = 7;
    if *M.lock() != 7 {
        return Err("static mutex not updated");
    }
    let mut m = Mutex::new(3usize);
    *m.get_mut() = 4;
    if m.into_inner() != 4 {
        return Err("get_mut or into_inner returned wrong value");
    }
    Ok(())
}

#[test_case]
pub fn test_rwlock_many_readers() -> Result<(), &'static str> {
    let l = RwLock::new(10usize);
    let r1 = l.read();
    let r2 = l.read();
    if *r1 + *r2 != 20 {
        return Err("readers saw wrong value");
    }
    if l.try_write().is_some() {
        return Err("try_write succeeded while readers held the lock");
    }
    drop(r1);
    if l.try_write().is_some() {
        return Err("try_write succeeded while one reader held the lock");
    }
    drop(r2);
    if l.try_write().is_none() {
        return Err("try_write failed after every reader left");
    }
    Ok(())
}

#[test_case]
pub fn test_rwlock_writer_excludes() -> Result<(), &'static str> {
    let l = RwLock::new(0usize);
    {
        let mut w = l.write();
        *w = 9;
        if l.try_read().is_some() {
            return Err("try_read succeeded while a writer held the lock");
        }
        if l.try_write().is_some() {
            return Err("second try_write succeeded");
        }
    }
    if *l.read() != 9 {
        return Err("value not updated through write guard");
    }
    if l.try_write().is_none() {
        return Err("try_write failed after the reader left");
    }
    Ok(())
}

#[test_case]
pub fn test_debug_format() -> Result<(), &'static str> {
    use alloc::format;
    let m = Mutex::new(1usize);
    if format!("{:?}", m) != "Mutex { data: 1 }" {
        return Err("Mutex debug output wrong while unlocked");
    }
    let g = m.lock();
    if format!("{:?}", m) != "Mutex { <locked> }" {
        return Err("Mutex debug output wrong while locked");
    }
    drop(g);
    let l = RwLock::new(2usize);
    let r = l.read();
    if format!("{:?}", l) != "RwLock { data: 2 }" {
        return Err("RwLock debug output wrong while read-locked");
    }
    drop(r);
    let w = l.write();
    if format!("{:?}", l) != "RwLock { <locked> }" {
        return Err("RwLock debug output wrong while write-locked");
    }
    drop(w);
    Ok(())
}

#[cfg(test)]
fn s_interrupt_enabled() -> bool {
    let sstatus: usize;
    unsafe { core::arch::asm!("csrr {0}, sstatus", out(reg) sstatus) };
    sstatus & (1 << 1) != 0
}

#[test_case]
pub fn test_irq_mutex_disables_and_restores_interrupts() -> Result<(), &'static str> {
    let before = s_interrupt_enabled();
    let m = IrqMutex::new(0usize);
    {
        let mut g = m.lock();
        *g += 1;
        if s_interrupt_enabled() {
            return Err("Interrupts should be disabled while an IrqMutex is held");
        }
        // Nested guard: its drop must not re-enable interrupts while the outer is held
        let other = IrqMutex::new(0usize);
        drop(other.lock());
        if s_interrupt_enabled() {
            return Err("Dropping a nested guard should keep interrupts disabled");
        }
        if m.try_lock().is_some() {
            return Err("try_lock should fail while the lock is held");
        }
        if s_interrupt_enabled() {
            return Err("A failed try_lock should keep interrupts disabled");
        }
    }
    if s_interrupt_enabled() != before {
        return Err("Unlocking should restore the interrupt state");
    }
    if *m.lock() != 1 {
        return Err("IrqMutex should keep the written value");
    }
    Ok(())
}
