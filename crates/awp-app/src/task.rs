use crossbeam_channel::{Receiver, Sender, TryRecvError, bounded};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped;

pub struct Task<T>(Receiver<T>);

struct Reply<T> {
    sender: Option<Sender<T>>,
    ctx: egui::Context,
}

impl<T> Drop for Reply<T> {
    fn drop(&mut self) {
        self.sender = None;
        self.ctx.request_repaint();
    }
}

impl<T: Send + 'static> Task<T> {
    pub fn spawn(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Self {
        let (sender, receiver) = bounded(1);
        let reply = Reply {
            sender: Some(sender),
            ctx: ctx.clone(),
        };
        std::thread::spawn(move || {
            let result = work();
            if let Some(sender) = &reply.sender {
                let _ = sender.send(result);
            }
        });
        Self(receiver)
    }

    #[cfg(test)]
    pub fn is_ready(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn poll(&self) -> Option<Result<T, Stopped>> {
        match self.0.try_recv() {
            Ok(result) => Some(Ok(result)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Stopped)),
        }
    }
}
