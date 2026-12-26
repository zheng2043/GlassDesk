//! 数据库只有一把锁。同一个线程拿着它又来要一次，会永远等下去，整个 App 都跟着卡死；这里改成当场报错。
use std::{
    ops::{Deref, DerefMut},
    sync::{Mutex, MutexGuard},
    thread::{self, ThreadId},
};

pub struct Once<T> {
    data: Mutex<T>,
    holder: Mutex<Option<ThreadId>>,
}

pub struct Held<'a, T> {
    data: MutexGuard<'a, T>,
    holder: &'a Mutex<Option<ThreadId>>,
}

impl<T> Once<T> {
    pub fn new(data: T) -> Self {
        Once { data: Mutex::new(data), holder: Mutex::new(None) }
    }

    /// 某次操作出错后数据仍然可用，不必跟着报错。
    pub fn lock(&self) -> Held<'_, T> {
        let me = thread::current().id();
        let again = *self.holder.lock().unwrap_or_else(|e| e.into_inner()) == Some(me);
        assert!(!again, "同一个线程要了两次数据库");
        let data = self.data.lock().unwrap_or_else(|e| e.into_inner());
        *self.holder.lock().unwrap_or_else(|e| e.into_inner()) = Some(me);
        Held { data, holder: &self.holder }
    }
}

impl<T> Drop for Held<'_, T> {
    fn drop(&mut self) {
        *self.holder.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

impl<T> Deref for Held<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.data
    }
}

impl<T> DerefMut for Held<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// 0.15.1 和 0.16.0 的游戏页就是这样写的，一打开就卡死
    #[test]
    fn asking_twice_fails_instead_of_hanging() {
        let all = Arc::new(Once::new(vec![1, 2]));
        let twice = all.clone();
        let bad = thread::spawn(move || {
            let len = |v: &Once<Vec<i32>>| v.lock().len();
            twice.lock().get(len(&twice)).copied()
        });
        assert!(bad.join().is_err());
        // 出过错以后，别的照常能用
        all.lock().push(3);
        assert_eq!(all.lock().len(), 3);
    }

    #[test]
    fn threads_take_turns() {
        let n = Arc::new(Once::new(0));
        let all: Vec<_> = (0..8).map(|_| (n.clone(), ())).map(|(n, ())| thread::spawn(move || (0..500).for_each(|_| *n.lock() += 1))).collect();
        all.into_iter().for_each(|t| t.join().unwrap());
        assert_eq!(*n.lock(), 4000);
    }
}
