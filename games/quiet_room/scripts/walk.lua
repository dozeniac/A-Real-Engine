-- Walks where the camera looks. Needs a CharacterController.
local Walk = { speed = 1.7 } -- meters per second

function Walk:fixed_update()
	local camera = find("Camera")
	local want = input.direction()
	local ahead, right = camera.forward, camera.right
	ahead.y, right.y = 0, 0
	local way = right:normalized() * want.x + ahead:normalized() * want.y
	self.entity.velocity = vec(way.x * self.speed, self.entity.velocity.y, way.z * self.speed)
end

return Walk
