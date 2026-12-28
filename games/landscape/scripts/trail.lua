-- Presses the snow only while the feet are on the ground.
local Trail = {}

function Trail:update()
	local on = self.entity.grounded
	if on ~= self.on then
		self.on = on
		self.entity:set("SnowTrail", { active = on })
	end
end

return Trail
