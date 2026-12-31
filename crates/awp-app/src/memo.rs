use crate::task::Task;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stamp {
    pub text: u64,
    pub insights: u64,
}

impl Stamp {
    pub fn whole(text: u64) -> Self {
        Self {
            text,
            insights: text,
        }
    }
}

pub struct Memo<K, T> {
    known: Option<(K, Option<T>)>,
    running: Option<(K, Task<T>)>,
}

impl<K, T> Default for Memo<K, T> {
    fn default() -> Self {
        Self {
            known: None,
            running: None,
        }
    }
}

impl<K: PartialEq, T> Memo<K, T> {
    pub fn get(&mut self, key: K, make: impl FnOnce() -> T) -> &T {
        let known = self.known.take().filter(|(known, _)| *known == key);
        let value = known.and_then(|(_, value)| value).unwrap_or_else(make);
        self.known.insert((key, None)).1.insert(value)
    }

    pub fn latest(&self) -> Option<&T> {
        self.known.as_ref()?.1.as_ref()
    }

    pub fn exact(&self, key: &K) -> Option<&T> {
        self.latest().filter(|_| self.is_settled(key))
    }

    pub fn take(&mut self, key: &K) -> Option<T> {
        let known = self.known.as_mut();
        known.filter(|(known, _)| known == key)?.1.take()
    }

    pub fn is_settled(&self, key: &K) -> bool {
        self.known.as_ref().is_some_and(|(known, _)| known == key)
    }

    pub fn has_failed(&self) -> bool {
        matches!(self.known, Some((_, None)))
    }
}

impl<K: PartialEq, T: Send + 'static> Memo<K, T> {
    pub fn want<W>(&mut self, ctx: &egui::Context, key: K, work: impl FnOnce() -> W)
    where
        W: FnOnce() -> T + Send + 'static,
    {
        if let Some((asked, task)) = self.running.take() {
            match task.poll() {
                Some(result) => self.known = Some((asked, result.ok())),
                None => {
                    self.running = Some((asked, task));
                    return;
                }
            }
        }
        if !self.is_settled(&key) {
            self.running = Some((key, Task::spawn(ctx, work())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Memo;
    use crossbeam_channel::bounded;
    use std::time::{Duration, Instant};

    fn settled(memo: &mut Memo<u8, u8>, key: u8) {
        let start = Instant::now();
        while !memo.is_settled(&key) {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::yield_now();
            memo.want(&egui::Context::default(), key, || || panic!("asked twice"));
        }
    }

    #[test]
    fn the_last_answer_stays_until_the_next_one_arrives() {
        let ctx = egui::Context::default();
        let mut memo = Memo::default();
        memo.want(&ctx, 1, || || 10);
        settled(&mut memo, 1);
        assert_eq!(memo.exact(&1), Some(&10));

        let (release, released) = bounded::<()>(1);
        memo.want(&ctx, 2, || {
            move || {
                released.recv().unwrap();
                20
            }
        });
        assert_eq!((memo.latest(), memo.exact(&2)), (Some(&10), None));
        release.send(()).unwrap();
        settled(&mut memo, 2);
        assert_eq!(memo.latest(), Some(&20));
        assert_eq!(*memo.get(2, || panic!("asked twice")), 20);
        assert_eq!(*memo.get(3, || 30), 30);
    }
}
