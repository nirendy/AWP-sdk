use crate::task::{Stopped, Task};

pub struct Ready<K, T> {
    known: Option<(K, Option<T>)>,
    running: Option<(K, Task<T>)>,
}

impl<K, T> Default for Ready<K, T> {
    fn default() -> Self {
        Self {
            known: None,
            running: None,
        }
    }
}

impl<K: PartialEq, T: Send + 'static> Ready<K, T> {
    pub fn want<W>(&mut self, ctx: &egui::Context, key: K, work: impl FnOnce() -> W)
    where
        W: FnOnce() -> T + Send + 'static,
    {
        if let Some((asked, task)) = self.running.take() {
            match task.poll() {
                Some(Ok(value)) => self.known = Some((asked, Some(value))),
                Some(Err(Stopped)) => self.known = Some((asked, None)),
                None => {
                    self.running = Some((asked, task));
                    return;
                }
            }
        }
        if self.known.as_ref().is_none_or(|(known, _)| *known != key) {
            self.running = Some((key, Task::spawn(ctx, work())));
        }
    }

    pub fn latest(&self) -> Option<&T> {
        self.known.as_ref()?.1.as_ref()
    }

    pub fn exact(&self, key: &K) -> Option<&T> {
        let (known, value) = self.known.as_ref()?;
        value.as_ref().filter(|_| known == key)
    }

    pub fn has_failed(&self) -> bool {
        matches!(self.known, Some((_, None)))
    }
}
