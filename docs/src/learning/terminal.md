# The terminal

Press `.` to open the board terminal, `Esc` to close it.

![The terminal with the first task and the board computer](../images/terminal.jpg)

The terminal has the editor on the left and, below it, the task and the latest
messages. On the right is the [board computer](board-computer.md). In a small
window the conversation lies over the code; switch with **Ask** and **To code**.

## Writing code

`Cmd`+`S` (Windows and Linux: `Ctrl`+`S`) saves the file. The game compiles it
right away and loads it into the ship. The word at the top right tells you the
state:

| State | Meaning |
|---|---|
| RUNNING | your program is loaded and answering |
| COMPILING | the compiler is working |
| ERROR | it does not compile; the last working version keeps running |
| CRASHED | it stopped while running, for example an endless loop |
| SETUP NEEDED | the Rust compiler or the WebAssembly target is missing; the board shows the command |

While the terminal is open, all keys go to the text.

| Key (macOS; elsewhere `Ctrl` instead of `Cmd`) | Effect |
|---|---|
| `Cmd`+`S` | save and run |
| `Cmd`+`Z` / `Cmd`+`Shift`+`Z` or `Cmd`+`Y` | undo / redo |
| `Cmd`+`C`, `X`, `V`, `A` | copy, cut, paste, select all |
| `Cmd`+`/` | comment line on / off |
| `Tab` / `Shift`+`Tab` | indent / outdent |
| `Cmd`+`E` | switch between code and question |

## Buttons

| Button | Effect |
|---|---|
| Save and run | like `Cmd`+`S` |
| Hint | reveal the next of three hints |
| Template | go back to the template (asks first) |
| Open externally | open the file in your system's text editor |
| Close | like `Esc` |

The tabs at the top switch between the files you have unlocked. Finished systems
keep running and you can still change them. If a file changes on disk while you
have unsaved text, the game asks which version to keep.

## Rules for your program

- It is ordinary Rust, compiled to WebAssembly and run in a sandbox.
- It is called often and must answer at once. An endless loop is stopped.
- It gets a small amount of memory and has no access to files or the network
  while it runs. Still, load only programs and saves from people you trust: the
  compiler itself is not locked in.
- `report!("angle {:.1}", s.angle);` writes a message onto the board, which
  helps when you search for a mistake.
