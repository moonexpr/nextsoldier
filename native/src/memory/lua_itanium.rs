//! GMod's Lua methods in linux64's server.so: each class's methods are `{ name, "", function }`
//! entries that static init writes into `.bss` (`docs/nextbot2-linux-plan.md` §0), so they are
//! found in the running process, or in a file whose static init was replayed
//! (`elf::parse_file_initialized`, the tests'). A method's function is a wrapper that checks its
//! arguments, then jumps to the body that does the work: the body is what a reader matches.

use crate::memory::image::Image;
use crate::memory::x86;

/// Where a Lua method's entry holds its function.
const FUNCTION_AFTER_NAME: usize = 16;
/// Where it holds the empty string after its name.
const EMPTY_AFTER_NAME: usize = 8;
/// How much of a wrapper is read for its jump to the body.
const WRAPPER: usize = 0xA0;

/// The bodies (RVAs) of every class's Lua method `name`: each entry of the tables static init
/// wrote into writable data that points at the name, its function's own body past the wrapper
/// that checks its arguments and jumps there (the wrapper itself where it jumps nowhere).
pub fn methods(image: &Image, name: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for string in image.suffixes(name) {
        for entry in image.pointers_to(string, true) {
            let at = |offset: usize| {
                image
                    .word(entry + offset)
                    .map(|word| word.wrapping_sub(image.base) as usize)
            };
            let empty = at(EMPTY_AFTER_NAME).and_then(|s| image.code(s, 1)) == Some(&[0][..]);
            let Some(function) = at(FUNCTION_AFTER_NAME).filter(|f| empty && image.is_code(*f))
            else {
                continue;
            };
            let body = image
                .code_upto(function, WRAPPER)
                .and_then(|code| x86::decode(code, function))
                .and_then(|body| body.last().cloned())
                .filter(|last| last.flow == x86::Flow::Jump)
                .and_then(|last| last.target)
                .unwrap_or(function);
            found.push(body);
        }
    }
    found
}
