//! Room for the signals of Linux while C# runs.
//!
//! When a script uses something that is `null`, Linux sends the signal SIGSEGV,
//! and .NET makes an exception of it. Signals run on a stack of their own. Rust
//! gives its threads one of 8 KB, which .NET then uses too, and just fits into.
//! Processors with AVX-512 or AMX save several KB more there, so it overflows, and
//! the mistake in a script ends the whole game. So threads get a larger one.

use std::cell::OnceCell;
use std::ptr::null_mut;

/// Enough for .NET and the largest registers there are (about 11 KB with AMX).
const ROOM: usize = 128 * 1024;

thread_local! {
    static STACK: OnceCell<Option<Stack>> = const { OnceCell::new() };
}

/// Gives this thread the larger stack, once. If there is no memory for it, the
/// thread keeps the one it has.
pub(crate) fn make_room() {
    // Without access, the thread is ending, and nothing can be kept any more.
    STACK
        .try_with(|stack| _ = stack.get_or_init(Stack::new))
        .ok();
}

struct Stack {
    /// Begins with a page that cannot be used, so that an overflow is noticed.
    memory: *mut libc::c_void,
    size: usize,
}

impl Stack {
    fn new() -> Option<Self> {
        // Safety: the memory is new, belongs to nobody else, and stays until the
        // thread ends.
        unsafe {
            let guard = usize::try_from(libc::sysconf(libc::_SC_PAGESIZE)).ok()?;
            let size = guard + ROOM;
            let usable = libc::PROT_READ | libc::PROT_WRITE;
            let kind = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
            let memory = libc::mmap(null_mut(), size, usable, kind, -1, 0);
            if memory == libc::MAP_FAILED {
                return None;
            }
            let stack = Self { memory, size };
            let place = libc::stack_t {
                ss_sp: memory.byte_add(guard),
                ss_flags: 0,
                ss_size: ROOM,
            };
            let good = libc::mprotect(memory, guard, libc::PROT_NONE) == 0
                && libc::sigaltstack(&place, null_mut()) == 0;
            good.then_some(stack)
        }
    }

    /// Whether signals of this thread run here.
    fn is_used(&self) -> bool {
        current().is_some_and(|stack| {
            let start = self.memory as usize;
            (start..start + self.size).contains(&(stack.ss_sp as usize))
        })
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        // Safety: nothing uses the memory after it is no longer the stack. What was
        // there before is not put back: Rust has freed it when a thread ends.
        unsafe {
            if self.is_used() {
                let none = libc::stack_t {
                    ss_sp: null_mut(),
                    ss_flags: libc::SS_DISABLE,
                    ss_size: ROOM,
                };
                if libc::sigaltstack(&none, null_mut()) != 0 {
                    return;
                }
            }
            libc::munmap(self.memory, self.size);
        }
    }
}

/// The stack for signals of this thread.
fn current() -> Option<libc::stack_t> {
    // Safety: it only asks, and zeros are a valid answer.
    unsafe {
        let mut stack = std::mem::zeroed::<libc::stack_t>();
        let good = libc::sigaltstack(std::ptr::null(), &mut stack) == 0;
        (good && stack.ss_flags & libc::SS_DISABLE == 0).then_some(stack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_that_run_csharp_have_room_for_signals() {
        for _ in 0..3 {
            let thread = std::thread::spawn(|| {
                make_room();
                make_room();
                current().map(|stack| stack.ss_size)
            });
            assert_eq!(thread.join().unwrap(), Some(ROOM));
        }
    }
}
