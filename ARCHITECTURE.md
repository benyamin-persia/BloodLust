# Architecture

BloodLust is two programs that talk over a pipe.

```mermaid
flowchart LR
  person([You]) --> window
  browser([Browser, command line]) --> door
  subgraph window["bloodlust, in Rust"]
    pages[pages and widgets] --- bridge
    door --- bridge
    veins["veins: connections and files"] --- bridge
  end
  bridge -- "messages, one JSON line each" --> core
  core -- "events, one JSON line each" --> bridge
  subgraph core["bloodlust-core, in Blood"]
    engine --- ledger[(list, queues, settings)]
  end
  veins --> servers[(servers)]
  veins --> files[(downloads)]
```

**The core decides, the window shows, the veins carry.** Which part of a file is fetched by which
connection, when to try again, what a file is called and what an error means: all of it is the core's.
The window draws what it was told last and sends back what a person did. The veins do as they are
ordered and report. So the rules can be tested without a window, a network or a clock.

**Bytes never cross the pipe.** They go from a connection straight into the file.

**The core has no network.** `core/package.blood` lists what the program may use, and the compiler
refuses the rest.

## The map

| Folder | What it is |
|---|---|
| `core/` | the core |
| `core/fixtures/` | one line for every message and event, and for what may be told to another host; the tests of both sides read them |
| `crates/bloodlust/` | the window: pages, keys, tray, command line |
| `crates/bloodlust-art/` | the look: themes, type, ornament, signs, shaders, widgets |
| `crates/bloodlust-host/` | the veins, the door for browser and command line, the system |
| `crates/bloodlust-link/` | the protocol's types, and the core as a child process |
| `crates/rune/` | the list of what the app uses of Rune, the framework under the window |
| `extension/` | the browser extension |
| `xtask/` | the repository's own tasks: checks, packages, releases |
| `packaging/` | what the packages are made from, and tests that install them |

## The protocol

`crates/bloodlust-link/src/protocol.rs` describes every message; `core/protocol.blood` has the same
types. The window opens with `Hello`, and the core answers `Ready` and every section of its state.
After that only what changed travels: downloads one by one, the rest section by section, and what
moves five times a second as one `Pulse`.

`Host` and `Vein` go both ways. With the first, the core asks for something with a number, and the
answer carries that number. The second is about running downloads.

## How a file is split

The core keeps a list of segments that covers the file from the first byte to the last, without a gap
and without overlap. Each is done, idle, or owned by one connection, a *lane*.

A free lane takes the largest idle segment. When there is none, it helps the lane that would take
longest, and gets the second half of its rest. That takes two steps, because the other lane goes on
writing meanwhile: the core orders it to end earlier (`Trim`), and the new lane starts where the old
one says that it will really end (`Trimmed`). A model check in `core/` goes through every order in
which these messages can cross.

A server may refuse ranges, lie about them, or have another file by now. A lane checks the answer
before it writes a byte, and the core never puts parts of two versions together.

## What is on the disk is true

The list of downloads is a log to which each change adds one line, whatever the size of the list. At
the start it is folded into the last state. A line that a crash cut off is dropped.

The log says how far each segment is, and it only says so after the system confirmed that those bytes
are on the disk (`Kept`). So after a power cut a download may fetch a few seconds again, but it never
believes in bytes that are not there.

## Where time goes

- The window never waits for the core, the network or a disk. A pulse moves values that are on the
  screen, without building the page again.
- At rest nothing is drawn. Liquid moves only while something flows and the window is visible.
- The list is virtual: only the rows on the screen exist.
- A connection fills one buffer while the one before it is written. Only a fast one gets larger buffers,
  and all together have a bound.

## The door

Programs on this computer may add downloads through `127.0.0.1`. Each request needs the key from the
settings. Requests from web pages are refused, whatever key they have.
