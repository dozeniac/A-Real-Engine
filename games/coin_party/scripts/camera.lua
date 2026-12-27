-- Follows the figure of this computer. Everyone has a camera of their own.
local View = {
	turn = 0, -- degrees
	tilt = 32,
	distance = 9, -- meters
}

function View:update(dt)
	local look = actions.vector("Look")
	self.turn = self.turn - look.x
	self.tilt = math.max(12, math.min(70, self.tilt - look.y))
	local middle = vec(0, 0, 0)
	for _, player in ipairs(find_all("Player")) do
		if player.is_mine then
			middle = player.position
		end
	end
	local soft = 1 - math.exp(-8 * dt)
	self.middle = self.middle and self.middle + (middle - self.middle) * soft or middle
	local turn, tilt = math.rad(self.turn), math.rad(self.tilt)
	local away = vec(math.sin(turn) * math.cos(tilt), math.sin(tilt), math.cos(turn) * math.cos(tilt))
	self.entity.position = self.middle + away * self.distance
	self.entity:look_at(self.middle + vec(0, 0.6, 0))
end

return View
