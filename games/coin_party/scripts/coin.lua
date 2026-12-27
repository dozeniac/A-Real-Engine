-- Turns, and is taken by whoever touches it. The host decides who was first.
local Coin = {}

function Coin:update(dt)
	self.entity.children[1]:turn(vec(0, 120 * dt, 0))
end

function Coin:on_touch(other)
	if net.is_host() and other:script("player") and not self.taken then
		self.taken = true
		find("Game"):send("took", other.player, self.entity.position)
		self.entity:destroy()
	end
end

return Coin
