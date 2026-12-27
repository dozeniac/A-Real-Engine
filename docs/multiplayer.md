# Playing together

Friends play your game together, each on a computer of their own: over the internet or in the same
house, on Windows, on Linux and in browsers. One player is the **host**: that player's computer decides
what happens, and the others are guests. The game goes directly from player to player (**peer to peer**, over
WebRTC), so you need no server that runs it.

![Two players on an island with crates and coins, as the host sees them](https://arealengine.com/img/docs/multiplayer-game.webp "Coin party, the small game that this guide explains.")

Several players at one computer need nothing of this. How they share it is in
[Keys, gamepads and fingers](input.md).

## Try it first

1. Get the project `games/coin_party` from the [code of the engine](https://github.com/sysoutch/A-Real-Engine/tree/main/games/coin_party)
   and open it.
2. Press the button with the two people, next to Play, and choose **2** players.
3. Press **Play**. The game starts in the editor and in one more window.
4. Press **Host a game** in one of them, and **Join** in the other one.

![The menu next to Play, with the number of players and the network between them](https://arealengine.com/img/docs/multiplayer-menu.webp "Up to four players on one computer, and a network as bad as you like.")

Everything the other windows print and every mistake in their scripts is in the console of the editor, with
"Player 2:" in front. Stop closes them.

## Open and join a game

A script opens the game, and gets a short code for friends. Another one joins with it:

```lua
function Menu:on_click(button)
	if button.name == "Host" then
		net.host({ name = "Ada", players = 6 })
	elseif button.name == "Join" then
		net.join(find("Code").text, { name = "Ben" })
	end
end

function Menu:on_net(what, player, text)
	if what == "hosting" then
		print("Friends join with " .. text)
	elseif what == "ended" then
		print("It is over: " .. text)
	end
end
```

All scripts hear `on_net`:

| `what` | When | `player` and `text` |
| --- | --- | --- |
| `"hosting"` | The game is open | 1, and the code |
| `"joined"` | This computer takes part now | Its own number |
| `"player joined"` | Somebody else came | Their number and name |
| `"player left"` | Somebody else went | Their number and name |
| `"ended"` | It is over, or joining did not work | 0, and why |

Guests see the scene of the host. It begins anew for them when they join, and when the host loads another scene, they
get that one too. `net.state()` says how it stands, `net.players()` who is there, and `net.set_open(false)`
lets nobody else in, such as during a round.

## Objects that everybody sees

Add the component **Networked** to objects that move or change, such as players, crates and doors. What always
stays the same, such as the ground and the houses, does not need it.

| Field | What it does |
| --- | --- |
| **Moved by** | **Player**: the computer of the player it belongs to moves it. That feels quick, and is right for figures. **Host**: only the host moves it, for crates, enemies and balls. **Nobody**: every computer moves it by itself, and only messages and shared values are sent |
| **Animation** | Sends which animation is playing |
| **Smooth** | How many seconds behind the others see it. A little delay hides messages that come late (**interpolation**) |
| **Leaves with player** | It vanishes when its player leaves |

Only the host makes and removes such objects: with `spawn` and `destroy`, as usual. They come and go at the guests
by themselves. So the host brings a figure for everyone who joins, and says whose it is:

```lua
function Game:on_net(what, player)
	if what == "player joined" and net.is_host() then
		local figure = spawn("prefabs/player.prefab.ron", vec(0, 2, 0))
		figure.player = player
	end
end
```

`net.is_host()` is also true while somebody plays alone, so you write the game once for both.

## Whose figure is it?

Every computer has all the figures, and the script runs on each of them. It asks first whether the figure is its own:

```lua
function Player:fixed_update()
	if not self.entity.is_mine then
		return
	end
	local want = actions.vector("Move")
	self.entity.velocity = vec(want.x * 5, self.entity.velocity.y, -want.y * 5)
end
```

The camera of each computer follows the figure that `is_mine`.

## Points, health and doors

Values that all have to know are shared by an object. Those who join later get them too:

```lua
figure:share("health", 70)                     -- the host, or the player it belongs to
local health = figure:shared("health") or 100  -- everyone
```

What happens only once is a message, such as a hit or a sound. The same object on the other computer hears it. From
the host it goes to all, and from a guest to the host:

```lua
function Player:on_perform(action)
	if action == "Attack" then
		self.entity:net_send("push", self.ahead)
	end
end

function Player:on_net_message(name, value, player)
	if name == "push" then
		self:push(value) -- the host pushes the crates
	end
end
```

The host does not hear its own messages, so it calls `self:push` directly. `scripts/player.lua` of Coin party shows both.

Two hints that save time:

- Let the **host decide** whatever only one can have, such as who took a coin. Two guests may touch it in the same moment.
- Objects with Networked reach a guest a moment after the rest of the scene. Ask whether `find` found one.

## A bad network

At your desk every message arrives at once. For a friend in another country it takes a while (**latency**, or ping), and
on a phone some never arrive (**packet loss**). Choose such a network in the menu next to Play before you
show your game to anybody. A script can do the same with `net.simulate(0.1, 0.02, 0.05)`: a tenth of a second later,
up to 20 ms more by chance, and one of twenty lost.

If others jump instead of walking, raise **Smooth** a little. If your own figure answers late, it is moved by the host: let the player move it.

## Find each other

Two computers need a place to exchange the first messages: the **lobby**. After that they talk directly.

**In the same house**, the computer of the host is the lobby, and you have to set up nothing. Friends join with its
address, which `net.address()` says there:

```lua
net.join("", { lobby = "192.168.1.20" })
```

Windows may ask the host once whether the game may use the network.

**Over the internet**, you run a small program on a server of yours, `real_lobby`. It only passes on the first messages, and
keeps nothing. Build it from the code of the engine:

```
cargo build --release -p real_lobby
real_lobby --address 0.0.0.0:7780 --stun stun:stun.example.com:3478
```

A **STUN** server tells players which address their home has outside. You can run one yourself, such as
coturn, or use one that others offer. Then write the address of your lobby into the project: click on empty ground, and open
**Project** in the Inspector. The field is called **Lobby**. Put a web server with a certificate in front of it, so that the address begins with
`wss://`: pages with `https://` may not talk to anything else. Start `real_lobby` with `--behind-proxy` then.

![The settings of the project with the field Lobby](https://arealengine.com/img/docs/multiplayer-lobby.webp "Empty means the computer of the host.")

Games in browsers always need such a lobby, because a browser cannot be one.

## What to know

- When the host leaves, the game is over for all. Say so in `on_net`, where `"ended"` brings the reason.
- Some networks, such as those of companies and some phones, let nobody through directly. Their players cannot take part yet: relays (**TURN**) are not supported.
- Friends will play fair, strangers may not. With **Moved by: Player** a changed game can put its figure anywhere. Let the host move and check what matters.
- The connection is always encrypted, and nothing that arrives is run as code.
- Players see the network address of whom they play with, as in every game that goes directly from player to player.

Every function is in [Script functions](script-api.md). Pages written for three.js use what
browsers have instead: `WebSocket`, `RTCPeerConnection` and `fetch`, see [Games written for three.js](threejs.md).
