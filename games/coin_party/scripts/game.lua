-- Brings the figures and the coins, and counts. The menu opens and joins games.
-- The host decides: `net.is_host()` is also true for somebody who plays alone, so the
-- same lines are for both.
local Game = {
	coins = 7, -- on the island at the same time
}

local SHIRTS = {
	vec(0.05, 0.3, 0.75), vec(0.8, 0.12, 0.08), vec(0.1, 0.5, 0.15),
	vec(0.85, 0.5, 0.05), vec(0.45, 0.12, 0.65), vec(0.1, 0.55, 0.6),
}

function Game:start()
	self.figures = {}
	self.points = {}
end

-- The menu calls this at the host, and for somebody who plays alone.
function Game:begin()
	self:add(net.player())
	for _ = 1, self.coins do
		self:drop_coin()
	end
end

function Game:add(player)
	local angle = player * 1.05
	local figure = spawn("prefabs/player.prefab.ron", vec(math.sin(angle) * 3, 1.2, math.cos(angle) * 3))
	-- From here on that player's computer moves it.
	figure.player = player
	figure:share("shirt", SHIRTS[(player - 1) % #SHIRTS + 1])
	self.figures[player] = figure
	self.points[player] = 0
	self:tell()
end

-- Everyone knows what the object shares, also those who join later.
function Game:tell()
	local list = {}
	for player, points in pairs(self.points) do
		list[#list + 1] = { player = player, points = points }
	end
	table.sort(list, function(a, b) return a.points > b.points or (a.points == b.points and a.player < b.player) end)
	self.entity:share("points", list)
end

function Game:drop_coin()
	local place = vec(math.random() * 12 - 6, 0.9, math.random() * 12 - 6)
	spawn("prefabs/coin.prefab.ron", place)
end

-- A coin calls this, only at the host.
function Game:took(player, place)
	self.points[player] = (self.points[player] or 0) + 1
	self:tell()
	self:drop_coin()
	self:shine(place)
	self.entity:net_send("shine", place)
end

function Game:shine(place)
	particles.play("sparks", place, { scale = 0.5 })
	audio.play("coin", { variation = 0.1 })
end

function Game:on_net_message(name, value)
	if name == "shine" then
		self:shine(value)
	end
end

function Game:on_net(what, player)
	if what == "player joined" and net.is_host() then
		self:add(player)
	elseif what == "player left" and net.is_host() then
		-- The figure goes by itself: that is a setting of Networked.
		self.figures[player], self.points[player] = nil, nil
		self:tell()
	end
end

return Game
