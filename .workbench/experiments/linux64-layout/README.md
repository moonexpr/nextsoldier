# linux64-layout

**Question:** Where does GMod's linux64 `server.so` put what the engine binding reads (vtable
slots, entity fields, the Lua methods' functions), and how does GCC's code for them differ from
MSVC's?

## How to run

Against a server.so on disk (`objdump`, numpy, and claude-config2's `app/sourcetools`):

    python3 probe.py SERVER_SO tables|slot|at|lua|luafn ...
    python3 events.py SERVER_SO        # each responder slot: the event it names, the Action slot it calls

Against a running srcds (the Lua method tables are filled by static constructors, so only a
live process has them):

    python3 live.py PID IsOnGround GetVelocity ...

## Status

Answered for build 27328237 (x86-64 branch of app 4020). The answers are the linux64 values of
`native/layout.toml` and `native/api/layout.toml`, the GCC matchers in
`native/src/memory/x86.rs` and `native/src/nb_body/reach.rs`, and their tests. Every part is read now. `engine.ComputePath` binds another way than win64's
(`Path::Compute` is inlined into GMod's Lua method, so its cost's vtable slot is ours while the module is open); kept for the next build's reading.
