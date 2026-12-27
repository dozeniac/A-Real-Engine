-- Who plays, the points, and what is written on the screen.
local Game = {
	most_players = 2,
}

-- Where each player starts and what they wear.
local PLAYERS = {
	{ place = vec(-1.5, 1.2, 4), shirt = vec(0.05, 0.3, 0.75) },
	{ place = vec(1.5, 1.2, 4), shirt = vec(0.8, 0.12, 0.08) },
}

function Game:start()
	self.points = { 0, 0 }
	self.figures = {}
	-- `on_input` tells about players and devices, and "Pause" arrives in `on_perform`.
	self.entity:hear_action("Pause")
	-- Whoever presses a button on a gamepad that nobody has plays along.
	actions.start_joining(self.most_players)
	self:add(1)
end

function Game:add(player)
	local one = PLAYERS[player]
	if self.figures[player] or not one then
		return
	end
	local figure = spawn("prefabs/player.prefab.ron", one.place)
	figure:script("player").player = player
	figure.children[1].children[1]:set("Figure", { shirt = one.shirt, hat_color = one.shirt })
	self.figures[player] = figure
end

function Game:on_input(what, player)
	if what == "joined" then
		self:add(player)
		audio.play("coin")
	elseif what == "left" and self.figures[player] then
		self.figures[player]:destroy()
		self.figures[player] = nil
	elseif what == "lost" then
		-- A gamepad without a battery: wait until it is back.
		find("Menu").visible = true
	end
end

function Game:on_perform(action)
	if action == "Pause" then
		self:pause()
	end
end

-- While a window is open, the engine lets the map "Player" rest, so nobody walks.
function Game:pause()
	local menu = find("Menu")
	if not find("Controls").visible then
		menu.visible = not menu.visible
	end
end

function Game:score(player)
	self.points[player] = self.points[player] + 1
	audio.play("coin", { variation = 0.05 })
end

function Game:update()
	local open = find("Menu").visible or find("Controls").visible
	time.set_speed(open and 0 or 1)
	find("Leave").visible = self.figures[2] ~= nil
	find("Hints").visible = not open and actions.scheme(1) ~= "Touch"
	for player = 1, self.most_players do
		local text = "Another gamepad: press a button to join"
		if self.figures[player] then
			text = "Player " .. player .. ":  " .. self.points[player]
		end
		find("Points " .. player).text = text
	end
	-- `prompt` knows what the player holds in their hands, and which keys they chose.
	local hints = {}
	for _, action in ipairs({ "Move", "Jump", "Attack", "Sprint", "Pause" }) do
		hints[#hints + 1] = action .. ": " .. actions.prompt(action)
	end
	find("Hints").text = table.concat(hints, "     ")
end

-- The button "Player 2 leaves" calls this: it is set under Events in the Inspector.
function Game:send_away()
	actions.leave(2)
end

return Game
