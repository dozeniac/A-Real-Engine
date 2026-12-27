-- Walks in a 2D world seen from above. Needs a RigidBody without gravity.
local Walk = {
	speed = 6, -- meters per second
}

function Walk:fixed_update()
	local want = actions.vector("Move")
	self.entity.velocity = vec(want.x, want.y, 0) * self.speed
end

return Walk
