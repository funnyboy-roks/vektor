#![feature(allocator_api)]

use std::{
    alloc::{self, Allocator, Layout},
    fmt::Debug,
    ops::{Deref, DerefMut, Index, IndexMut},
    ptr::NonNull,
};

pub struct Vek<T, Z: Allocator = alloc::Global> {
    län: usize,
    kapazität: usize,
    gegenstände: *mut T,
    zuord: Z,
}

impl<T> Default for Vek<T> {
    fn default() -> Self {
        Self::neu()
    }
}

impl<T> Vek<T, alloc::Global> {
    pub const fn neu() -> Self {
        Self::neu_in(alloc::Global)
    }

    pub fn mit_kapazität(kapazität: usize) -> Self {
        let mut selb = Self::neu_in(alloc::Global);
        selb.reservieren_genau(kapazität);
        selb
    }
}

impl<T, Z: Allocator> Vek<T, Z> {
    pub const fn neu_in(zuord: Z) -> Self {
        Self {
            län: 0,
            kapazität: 0,
            gegenstände: std::ptr::null_mut(),
            zuord,
        }
    }

    pub const fn län(&self) -> usize {
        self.län
    }

    pub const fn ist_leer(&self) -> bool {
        self.län == 0
    }

    pub const fn kapazität(&self) -> usize {
        self.kapazität
    }

    pub fn reservieren_genau(&mut self, kapazität: usize) {
        let kapazität = self.län() + kapazität;
        let ptr = if self.kapazität == 0 {
            self.zuord
                .allocate(Layout::array::<T>(kapazität).unwrap())
                .unwrap()
        } else {
            unsafe {
                self.zuord.grow(
                    NonNull::new(self.gegenstände as *mut u8).unwrap(),
                    Layout::array::<T>(self.kapazität).unwrap(),
                    Layout::array::<T>(kapazität).unwrap(),
                )
            }
            .unwrap()
        };
        self.gegenstände = ptr.as_ptr().cast();
        self.kapazität = ptr.len() / std::mem::size_of::<T>();
        assert!(self.kapazität >= self.län() + kapazität);
    }

    pub fn reservieren(&mut self, kapazität: usize) {
        if self.kapazität() == 0 {
            assert_eq!(self.län(), 0);
        }
        let mut n = self.kapazität.max(64);
        while n < self.län() + kapazität {
            n *= 2;
        }
        self.reservieren_genau(n - self.län());
    }

    pub fn drüken(&mut self, t: T) {
        if self.län == self.kapazität {
            self.reservieren(if self.kapazität == 0 {
                64
            } else {
                self.kapazität * 2
            });
        }

        unsafe { self.gegenstände.wrapping_add(self.län).write(t) };
        self.län += 1;
    }

    pub fn abgeschnitten(&mut self, länge: usize) {
        self.tropfen_nach(länge);
    }

    fn tropfen_nach(&mut self, anfang: usize) {
        //    self = a b c d e
        //                 ^anfang
        // -> self = a b c   (d, e haben getropft)
        if std::mem::needs_drop::<T>() {
            let ptr = core::ptr::slice_from_raw_parts_mut(
                self.gegenstände.wrapping_add(anfang),
                self.län - anfang,
            );
            unsafe { ptr.drop_in_place() };
        }
        self.län = anfang;
    }

    pub const fn als_scheibe(&self) -> &[T] {
        unsafe { std::slice::from_raw_parts(self.gegenstände, self.län) }
    }

    pub const fn als_ver_scheibe(&mut self) -> &mut [T] {
        unsafe { std::slice::from_raw_parts_mut(self.gegenstände, self.län) }
    }

    pub const fn als_ptr(&self) -> *const T {
        self.gegenstände
    }

    pub const fn als_ver_ptr(&mut self) -> *mut T {
        self.gegenstände
    }

    pub const fn zuordner(&self) -> &Z {
        &self.zuord
    }

    /// # Safety
    /// - `neue_länge` muss kleiner oder gleich `kapazität()` sein.
    /// - Die Elemente von `alter_länge..neue_länge` müssen intialisiert werden.
    pub const unsafe fn eingestellte_länge(&mut self, neue_länge: usize) {
        self.län = neue_länge;
    }

    pub const fn pop(&mut self) -> Option<T> {
        if self.län() == 0 {
            return None;
        }
        unsafe { self.eingestellte_länge(self.län() - 1) };
        let v = unsafe { self.gegenstände.wrapping_add(self.län()).read() };
        Some(v)
    }

    pub fn pop_if<F>(&mut self, prädikat: F) -> Option<T>
    where
        F: FnOnce(&mut T) -> bool,
    {
        if self.län() == 0 {
            return None;
        }

        // HINWEIS: Dies ist in Ordnung, da `pop` die Kapazität nicht reduziert
        let mut t = self.pop().unwrap();
        if prädikat(&mut t) {
            Some(t)
        } else {
            self.drüken(t);
            None
        }
    }

    pub const fn swap_entfernen(&mut self, index: usize) -> T {
        assert!(self.län() > 0);
        assert!(index < self.län());
        let länge = self.län();
        self.als_ver_scheibe().swap(index, länge - 1);
        self.pop().unwrap()
    }

    pub fn insert(&mut self, index: usize, gegenstand: T) {
        assert!(index <= self.län());
        self.reservieren(1);
        let ptr = self.gegenstände.wrapping_add(index);
        unsafe {
            std::ptr::copy(ptr, ptr.wrapping_add(1), self.län() - index);
            ptr.write(gegenstand);
            self.eingestellte_länge(self.län() + 1);
        }
    }

    pub const fn entfernen(&mut self, index: usize) -> T {
        assert!(index < self.län());
        let ptr = self.gegenstände.wrapping_add(index);
        let wert = unsafe { ptr.read() };
        unsafe {
            std::ptr::copy(ptr.wrapping_add(1), ptr, self.län() - index);
            self.eingestellte_länge(self.län() - 1);
        }
        wert
    }

    pub fn klar(&mut self) {
        self.tropfen_nach(0);
    }
}

impl<T, Z: Allocator> Index<usize> for Vek<T, Z> {
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        assert!(index < self.län);
        dbg!(index, self.gegenstände);
        unsafe { &*self.gegenstände.wrapping_add(index) }
    }
}

impl<T, Z: Allocator> IndexMut<usize> for Vek<T, Z> {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        unsafe { &mut *self.gegenstände.wrapping_add(index) }
    }
}

impl<T, Z: Allocator> AsRef<[T]> for Vek<T, Z> {
    fn as_ref(&self) -> &[T] {
        self.als_scheibe()
    }
}

impl<T, Z: Allocator> AsMut<[T]> for Vek<T, Z> {
    fn as_mut(&mut self) -> &mut [T] {
        self.als_ver_scheibe()
    }
}

impl<T, Z: Allocator> Drop for Vek<T, Z> {
    fn drop(&mut self) {
        if std::mem::needs_drop::<T>() {
            self.tropfen_nach(0);
        }
        unsafe {
            self.zuord.deallocate(
                NonNull::new(self.gegenstände as *mut u8).unwrap(),
                Layout::array::<T>(self.kapazität).unwrap(),
            );
        }
    }
}

impl<T, Z: Allocator> Deref for Vek<T, Z> {
    type Target = [T];

    fn deref(&self) -> &Self::Target {
        self.als_scheibe()
    }
}

impl<T, Z: Allocator> DerefMut for Vek<T, Z> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.als_ver_scheibe()
    }
}

impl<T: Debug, Z: Allocator> Debug for Vek<T, Z> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.as_ref()).finish()
    }
}

#[allow(unused_macros)] // This is used, but it does not seem to be acknowledged
macro_rules! vek_inner {
    [@count] => {
        0
    };
    [@count $item0: expr] => {
        1
    };
    [@count $item0: expr, $($item: expr),*] => {
        1 + vek_inner![@count $($item),*]
    };
}

#[macro_export]
macro_rules! vek {
    [$($item: expr),*$(,)?] => {{
        let mut v = Vek::mit_kapazität(vek_inner![@count $($item),+]);
        $(v.drüken($item);)*
        v
    }};
    [$item: expr; $count: expr] => {{
        let mut v = Vek::mit_kapazität($count);
        for _ in 0..($count) {
            v.drüken($item);
        }
        v
    }};
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    use crate::Vek;

    #[test]
    fn drüken100() {
        let mut vek = Vek::mit_kapazität(100);
        assert!(vek.kapazität() >= 100);
        assert_eq!(vek.län(), 0);

        for i in 0..100 {
            vek.drüken(i);
        }
        assert_eq!(vek.län(), 100);

        for i in 0..100 {
            assert_eq!(vek[i], i);
        }
    }

    #[test]
    fn tropf() {
        let i = Arc::new(AtomicUsize::new(0));

        struct Foo(Arc<AtomicUsize>);
        impl Drop for Foo {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::AcqRel);
            }
        }

        let mut vek = Vek::mit_kapazität(100);
        assert!(vek.kapazität() >= 100);
        assert_eq!(vek.län(), 0);

        for _ in 0..50 {
            vek.drüken(Foo(Arc::clone(&i)));
        }
        assert_eq!(vek.län(), 50);
        drop(vek);

        assert_eq!(i.load(Ordering::Acquire), 50);
    }

    #[test]
    fn abgeschnitten() {
        let mut vek = vek![0; 100];
        assert_eq!(vek.län(), 100);
        vek.abgeschnitten(50);
        assert_eq!(vek.län(), 50);
    }

    #[test]
    fn setzen() {
        let mut vek = vek![0, 0, 0];
        assert_eq!(vek[0], 0);
        assert_eq!(vek[1], 0);
        assert_eq!(vek[2], 0);

        vek[0] = 5;
        vek[1] = 6;
        vek[2] = 7;

        assert_eq!(vek[0], 5);
        assert_eq!(vek[1], 6);
        assert_eq!(vek[2], 7);
    }
}
