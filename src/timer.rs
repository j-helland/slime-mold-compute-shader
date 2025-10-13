pub struct Timer<'a> {
    name: &'a str,
    start: std::time::Instant,
}

impl<'a> Timer<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            start: std::time::Instant::now(),
        }
    }
}

impl Drop for Timer<'_> {
    fn drop(&mut self) {
        log::info!("Elapsed: {:<10.2?} ({})", self.start.elapsed(), self.name);
    }
}

macro_rules! timed {
    ($name:expr, $e:expr) => {{
        let timer = timer::Timer::new($name);
        let res = $e;
        drop(timer);
        res
    }};
}
pub(crate) use timed;
