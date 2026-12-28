-- Rides the waves and drifts a little.
local Float = {
	drift = 0.7, -- meters to every side
	deep = 0.08, -- how far it sinks in
}

function Float:start()
	self.home = self.entity.position
	self.time = 0
end

function Float:update(dt)
	self.time = self.time + dt
	local x = self.home.x + math.sin(self.time * 0.21) * self.drift
	local z = self.home.z + math.cos(self.time * 0.17) * self.drift
	local surface = water.height(vec(x, 0, z)) or 0
	self.entity.position = vec(x, surface - self.deep, z)
	self.entity.rotation = vec(math.sin(self.time * 1.1) * 9, 0, math.cos(self.time * 0.9) * 9)
end

return Float
