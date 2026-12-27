-- The window with the keys. Its buttons are named after what they change, such as
-- "Jump/Gamepad" or "Move/Keyboard and mouse/up".
local Rebind = {}

local SCHEMES = { "By itself", "Keyboard and mouse", "Gamepad", "Touch" }

local function parts(name)
	return string.match(name, "^([^/]+)/([^/]+)/?(.*)$")
end

-- What stands on a button: the key that the action has now.
local function shown(action, scheme, part)
	for _, one in ipairs(actions.controls(action)) do
		if (one.part or "") == part then
			for _, name in ipairs(one.schemes) do
				if name == scheme and one.control ~= "" then
					return one.text
				end
			end
		end
	end
	return "None"
end

function Rebind:start()
	self.buttons = {}
	for _, row in ipairs(find("Rows").children) do
		for _, cell in ipairs(row.children) do
			if parts(cell.name) then
				self.buttons[#self.buttons + 1] = cell
			end
		end
	end
	self.entity:hear_action()
end

function Rebind:update()
	if not self.entity.visible then
		return
	end
	for _, button in ipairs(self.buttons) do
		local action, scheme, part = parts(button.name)
		local waits = self.waiting == button.name and actions.is_rebinding()
		button.text = waits and "Press ..." or shown(action, scheme, part)
	end
end

function Rebind:say(text)
	find("Message").text = text
end

function Rebind:on_click(button)
	local action, scheme, part = parts(button.name)
	if action then
		self.waiting = button.name
		self:say("Press the new key or button. Escape keeps the old one.")
		-- A key that something else has already changes places with it.
		actions.rebind(action, {
			scheme = scheme,
			part = part ~= "" and part or nil,
			on_conflict = "swap",
		})
	elseif button.name == "Reset" then
		actions.reset()
		actions.save()
		self:say("All keys are as they were at first.")
	end
end

function Rebind:on_choose(_, index)
	actions.set_scheme(index > 0 and SCHEMES[index + 1] or nil)
end

function Rebind:on_change(_, value)
	-- The slider goes from 0 to 1, the sensitivity from 0.2 to 2.
	actions.set_sensitivity("Look", 0.2 + value * 1.8)
	actions.save()
end

function Rebind:on_input(what, _, more)
	if what ~= "rebound" then
		return
	end
	self.waiting = nil
	if more.result ~= "bound" then
		self:say("Nothing was changed.")
		return
	end
	actions.save()
	-- `more.action` has its map in front, such as "Player/Jump".
	local text = string.match(more.action, "[^/]+$") .. " is now " .. more.text .. "."
	if #more.conflicts > 0 then
		text = text .. " " .. table.concat(more.conflicts, ", ") .. " got the old one."
	end
	self:say(text)
end

return Rebind
