-- What is written on the screen, and the buttons that open or join a game.
local Menu = {
	most_players = 6,
}

function Menu:start()
	self.entity:hear_action("Pause")
	-- A guest gets the scene of the host anew after joining.
	self.playing = net.state() == "joined"
	find("Menu").visible = not self.playing
	find("Name").text = save.read("name") or ""
	-- Why the last game ended, if somebody has to know.
	find("Problem").text = save.read("problem") or ""
	save.write("problem", "")
end

-- What this player is called, for the others.
function Menu:name()
	local name = find("Name").text
	save.write("name", name)
	return name ~= "" and name or "Somebody"
end

function Menu:begin()
	self.playing = true
	find("Menu").visible = false
	find("Game"):send("begin")
end

function Menu:on_click(button)
	local name = button.name
	if name == "Alone" then
		self:begin()
	elseif name == "Host" then
		find("Problem").text = "One moment…"
		net.host({ name = self:name(), players = self.most_players })
	elseif name == "Join" then
		-- Without a code it is the newest game in the same network.
		find("Problem").text = "One moment…"
		local where = { name = self:name() }
		local code = find("Code").text
		if code:find("%.") then
			-- The address of a host in the same house, such as 192.168.1.20.
			code, where.lobby = "", code
		end
		net.join(code, where)
	elseif name == "Continue" then
		find("Pause").visible = false
	elseif name == "Leave" and net.state() == "off" then
		scene.restart()
	elseif name == "Leave" then
		net.leave()
	end
end

function Menu:on_net(what, _, text)
	if what == "hosting" then
		self:begin()
	elseif what == "ended" then
		save.write("problem", text or "")
		scene.restart()
	end
end

function Menu:on_perform()
	if self.playing then
		find("Pause").visible = not find("Pause").visible
		find("Address").visible = net.state() == "hosting"
		find("Address").text = "In your network others can also join with " .. net.address()
	end
end

function Menu:update()
	find("Status").visible = self.playing
	find("Points").visible = self.playing
	-- Objects with Networked reach a guest a moment after the rest of the scene.
	local game = find("Game")
	if not self.playing or not game then
		return
	end
	local players = {}
	for _, one in ipairs(net.players()) do
		players[one.id] = one
	end
	local lines = {}
	for _, one in ipairs(game:shared("points") or {}) do
		local name = "You"
		if one.player ~= net.player() and players[one.player] then
			name = players[one.player].name
		end
		lines[#lines + 1] = string.format("%s   %d", name, one.points)
	end
	find("Points").text = table.concat(lines, "\n")
	local status = ""
	if net.state() == "hosting" then
		status = "Your code: " .. net.code()
	elseif players[net.player()] then
		status = string.format("%.0f ms to the host", players[net.player()].ping * 1000)
	end
	find("Status").text = status
end

return Menu
