## What is new in 0.6.0

**Play together**
- Games over the network: one player is the host, and friends join from Windows, Linux or a browser
- In the same house they join with the address of the host. For the internet and for browsers, you run a small lobby program on a server
- Try it alone: the editor opens more windows for more players, with a network as slow as you like

**The editor**
- Input actions: games ask for "Jump" instead of a key. Players can change keys, and gamepads and touch work by themselves
- A texture generator for ground, walls and floors, realistic, stylized, low poly or as pixel art
- A library of free models, effects, sounds and working systems, one double-click away
- New projects are places to walk around in. The game type Hybrid switches between 2D and 3D while you play
- Fields of scripts can hold objects and events, set in the Inspector, with tooltips from your comments
- The hub and the editor rest when nothing moves, and show a loading screen while a project opens

**For games**
- Realistic light: light that bounces off walls, beams in the air, and a camera with depth of field
- Hands and feet that reach their goal, swimming, climbing and horse riding
- C# scripts run in browsers, and on phones there
- Cameras that draw into images, for minimaps, mirrors and screens
- Fewer draw calls: things that stand still are joined while the game runs
- A start screen "Made with A Real Engine", which you can change or turn off
- Games go on after the graphics card was lost, such as after a driver update

**Linux**
- The editor runs on Linux, and exports games for Linux, Windows and browsers

**Changed**
- C# scripts use the names of A Real Engine only
- The Melt Gun is no longer built in. Add it from the library

## Installing

The setup for Windows 10 and 11 is `a-real-engine-…-setup.exe` below. It installs for you alone, without an administrator, and adds A Real Engine to the Start menu. You can remove it again under Apps.

The setup is not signed yet. Windows may say that it does not know the publisher: choose "More info", then "Run anyway". The `.sha256` file has its checksum, and `licenses.txt` the licenses of the libraries in it.

For Linux, download `a-real-engine-…-linux-x86_64.tar.gz`, unpack it and start `real_editor`. The README in it says more.

Games to try in the browser, and the guides: https://arealengine.com

