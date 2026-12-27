-- Keeps all players in the picture. The first one turns it with "Look".
local View = {
	turn = 0, -- degrees
	tilt = 34,
	distance = 13, -- meters
}

function View:update(dt)
	local look = actions.vector("Look", 1)
	self.turn = self.turn - look.x
	self.tilt = math.max(12, math.min(70, self.tilt - look.y))

	local middle, count, apart = vec(), 0, 0
	local players = find_all("Player")
	for _, player in ipairs(players) do
		middle = middle + player.position
		count = count + 1
	end
	if count == 0 then
		return
	end
	middle = middle * (1 / count)
	middle.y = math.max(middle.y, 0)
	for _, player in ipairs(players) do
		apart = math.max(apart, player.position:distance(middle))
	end
	local soft = 1 - math.exp(-6 * dt)
	self.middle = self.middle and self.middle + (middle - self.middle) * soft or middle

	local turn, tilt = math.rad(self.turn), math.rad(self.tilt)
	local away = vec(math.sin(turn) * math.cos(tilt), math.sin(tilt), math.cos(turn) * math.cos(tilt))
	self.entity.position = self.middle + away * (self.distance + apart * 1.3)
	self.entity:look_at(self.middle)
end

return View
