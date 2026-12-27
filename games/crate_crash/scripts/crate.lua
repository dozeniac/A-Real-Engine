-- Remembers who hit it last. When it falls off the island, that player gets a point, and it
-- comes back from the sky.
local Crate = {
	below = -9, -- meters
}

function Crate:start()
	self.home = self.entity.position
end

function Crate:hit_by(player)
	self.player = player
end

function Crate:update()
	if self.entity.position.y > self.below then
		return
	end
	if self.player then
		find("Game"):send("score", self.player)
	end
	self.player = nil
	self.entity.velocity = vec()
	self.entity:teleport(self.home + vec(0, 9, 0))
end

return Crate
