-- The buttons in the pause menu that change how everything looks. U, K and L do
-- the same while playing. Belongs to the object that everything on the screen is
-- inside of.
local Interface = {}

local SKIES = { "Fair", "Golden hour", "Sunset", "Night", "Aurora", "Overcast", "Storm", "Candy" }
local STYLES = { "stylized", "low poly" }
local QUALITIES = { "low", "medium", "high", "ultra" }

local function after(list, current)
	for index, name in ipairs(list) do
		if name == current then
			return list[index % #list + 1]
		end
	end
	return list[1]
end

local function capital(text)
	return text:sub(1, 1):upper() .. text:sub(2)
end

function Interface:start()
	self.sky = SKIES[1]
	self:show()
end

function Interface:show()
	find("Sky").text = "Sky: " .. self.sky
	find("Style").text = "Style: " .. capital(style.get())
	find("Quality").text = "Quality: " .. capital(quality.get())
end

function Interface:change(what)
	if what == "Sky" then
		self.sky = after(SKIES, self.sky)
		sky.set(self.sky)
	elseif what == "Style" then
		style.set(after(STYLES, style.get()))
	elseif what == "Quality" then
		quality.set(after(QUALITIES, quality.get()))
	elseif what == "Start again" then
		find("Player"):teleport(self.home)
	end
	self:show()
end

function Interface:update()
	self.home = self.home or find("Player").position
	if input.key_pressed("u") then
		self:change("Sky")
	elseif input.key_pressed("k") then
		self:change("Style")
	elseif input.key_pressed("l") then
		self:change("Quality")
	end
end

function Interface:on_click(button)
	self:change(button.name)
end

return Interface
