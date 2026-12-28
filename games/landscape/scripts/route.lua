-- Leads someone or something around in a figure of eight, on the ground.
local Route = {
	middle = vec(0, 0, 0),
	reach = vec(4, 0, 2), -- how far it goes to both sides
	seconds = 20, -- for one round
	from = 0, -- where in the round it begins, 0 to 1
	lift = 0, -- meters above the ground
	rolls = 0, -- the radius of a ball that rolls, 0 for someone who walks
}

local HIGH = 30 -- from here down it looks for the ground

function Route:place(time)
	local angle = (time / self.seconds + self.from) * math.pi * 2
	local x = self.middle.x + self.reach.x * math.cos(angle)
	local z = self.middle.z + self.reach.z * (math.sin(angle * 2) + math.sin(angle)) * 0.5
	local floor = terrain.floor(vec(x, HIGH, z)) or 0
	return vec(x, floor + self.lift, z)
end

function Route:start()
	self.time = 0
	self.entity.position = self:place(0)
end

function Route:update(dt)
	self.time = self.time + dt
	local before, now = self.entity.position, self:place(self.time)
	local way = now - before
	self.entity.position = now
	if vec(way.x, 0, way.z):length() < 0.0001 then
		return
	end
	local turn = math.deg(math.atan(-way.x, -way.z))
	if self.rolls > 0 then
		self.rolled = (self.rolled or 0) - math.deg(way:length() / self.rolls)
		self.entity.rotation = vec(self.rolled, turn, 0)
	else
		self.entity.rotation = vec(0, turn, 0)
	end
end

return Route
