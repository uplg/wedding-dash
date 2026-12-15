-- Wedding Dash UI recorder (Lua 5.0): runs one script against host stubs
-- and dumps every host call (lua-recordings/*.json).
-- usage: lua50 record_ui.lua <script> <out.json> [preload.lua | allglobals]
local env = getfenv(0)
local ROOT = "/tmp/wd_extract/"
local orig_loadfile = loadfile
local rec = {}
local function loadpath(f)
  local cands = {}
  cands[1] = ROOT..f
  if string.sub(f,1,7) == "assets/" then cands[2] = ROOT..string.sub(f,8) end
  cands[3] = f
  cands[4] = ROOT..f..".lua"
  for i = 1, 4 do
    local cand = cands[i]
    if cand then
      local chunk, err = orig_loadfile(cand)
      if chunk then return chunk() end
    end
  end
  error("cannot load "..f)
end
dofile = function(f) return loadpath(f) end
require = function(f) loadpath(f); return 1 end

local function stub(name)
  return function(a,b,c,d,e,f)
    table.insert(rec, {name = name, args = {a,b,c,d,e,f}})
    return nil
  end
end
local stubnames = {
 "DebugOut","MakeDialog","SetDefaultStyle","PopModal","SwapToModal","DoModal","DoPause",
 "PauseCook","PauseWaitress","PauseDishBin","PauseSeating","UnpauseSeating",
 "PauseServerPickup","PauseRequests","UnpauseRequests","PauseAction","PauseAnims","PauseMenu",
 "UnpauseCook","UnpauseWaitress","UnpauseSeating","UnpauseSeating",
 "RestrictSeatingToSpecificChairNumber","TurnOffRestrictedSeating",
 "RestrictServerPickUpToGiftsOnly","RestrictServerPickUpToAppetizersOnly","RestrictServerPickUpToDinnersOnly","RestrictServerPickUpToCakeOnly",
 "TextBox","PlaceArrow","HideArrows","HideTextBox","StartBridesMaids","RestartLevel",
 "ShowTheHint","PauseComicScreenTimer","StartComicScreenTimer","PlayComicMusic",
 "OpenArcadeUpgrade","UpgradeDialog","UpgradeIt","SaveUpgrade","RevealPlanningButtons",
 "MetaMap","ToLevel","SetPlayerChoices","CloseWindow","QuitGame","ToggleFullScreen","ToggleSoundMute",
 "PlayButton","PauseComicScreenTime"
}
for i = 1, table.getn(stubnames) do
  env[stubnames[i]] = stub(stubnames[i])
end
-- identity constructors for UI descriptions
local function ident(name)
  return function(t) table.insert(rec, {name = name, args = {t}}); return t end
end
env["GameWindow"] = ident("GameWindow")
env["Bitmap"] = ident("Bitmap")
env["Button"] = ident("Button")
env["Text"] = ident("Text")
env["Slider"] = ident("Slider")
env["TextEdit"] = ident("TextEdit")
-- host constants (values only; sizes filled where known)
env["kMax"] = 100000
env["kPush"] = "kPush"
env["kToggle"] = "kToggle"
env["kRadio"] = "kRadio"
env["kCenter"] = 400
env["kHAlignCenter"] = 2
env["kHAlignLeft"] = 1
env["kHAlignRight"] = "kHAlignRight"
env["kVAlignCenter"] = 16
env["kVAlignTop"] = 8
env["kQuitNow"] = "kQuitNow"
env["Color"] = function(r,g,b,a) return {r = r, g = g, b = b, a = a} end
-- deterministic PRNG for GetRandomRange (used by AddGuests)
local seed = 1234567
env["GetRandomRange"] = function(lo, hi)
  seed = math.mod(seed * 1103515245 + 12345, 2147483648)
  if hi <= lo then return lo end
  return lo + (math.mod(seed, hi - lo + 1))
end
env["GetCurrentVenue"] = function() return 1 end
env["GetCurrentLevel"] = function() return 1 end
env["CurrentVenue"] = 1
env["CurrentLevel"] = 1


env["kHAlignRight"] = 4
env["kVAlignBottom"] = 32
for _,n in ipairs({"GetBestScore","GetLevelScore","IsLevelComplete","IsLevelUnlocked","IsVenueUnlocked","GetNumPlayers","GetPlayerName","GetCurrentPlayerScore","HasUpgrade","GetUpgrade","SetPlayerChoices","GetPlayerChoices"}) do
  env[n] = function(a,b,c) return 0 end
end


for _,n in ipairs({"SetStyle","CreditsWindow","MainMenu","MetaMap","OptionsWindow","PauseWindow","LevelDialog","SelectionDialog","UpgradeWindow","HiscoreWindow","Dialog","Window"}) do
  env[n] = ident(n)
end
env["gDialogTable"] = setmetatable({}, {__index = function(t,k) local v={}; rawset(t,k,v); return v end})
env["InQuitConfirm"] = function() return true end


env["BeginGroup"] = ident("BeginGroup")
env["EndGroup"] = function() return nil end
env["EnterNameWindow"] = ident("EnterNameWindow")
env["InGame"] = function() return false end
env["kButtonXFree"] = 100
env["kButtonYFree"] = 100


env["ChoosePlayerWindow"] = ident("ChoosePlayerWindow")
env["SetFocus"] = function() return nil end
env["kButtonXFromCenter"] = 100
env["kButtonYFromCenter"] = 100
env["kButtonWidth"] = 100
env["kButtonHeight"] = 40


env["SetCurrentGameMode"] = stub("SetCurrentGameMode")
env["DisplayDialog"] = stub("DisplayDialog")
env["GetCurrentGameMode"] = function() return 1 end
env["GetNumUsers"] = function() return 1 end
env["HideMainMenu"] = stub("HideMainMenu")
env["IsFirstTime"] = function() return false end

local function esc(s)
  local out = "\""
  for i = 1, string.len(s) do
    local c = string.sub(s, i, i)
    local b = string.byte(c)
    if c == "\\" then out = out.."\\\\"
    elseif c == "\"" then out = out.."\\\""
    elseif b == 10 then out = out.."\\n"
    elseif b == 13 then out = out.."\\r"
    elseif b == 9 then out = out.."\\t"
    elseif b < 32 then out = out..string.format("\\u%04x", b)
    else out = out..c end
  end
  return out.."\""
end
local seen = {}
local ser
function ser(v)
  local tv = type(v)
  if tv == "nil" then return "null"
  elseif tv == "boolean" then if v then return "true" else return "false" end
  elseif tv == "number" then return string.format("%.14g", v)
  elseif tv == "string" then return esc(v)
  elseif tv == "function" then return "\"<function>\""
  elseif tv == "table" then
    if seen[v] then return "\"<cycle>\"" end
    seen[v] = true
    -- collect keys
    local keys = {}
    local isarray = true
    local n = 0
    for k, val in pairs(v) do
      table.insert(keys, k)
      n = n + 1
      if type(k) ~= "number" or math.floor(k) ~= k or k < 1 then isarray = false end
    end
    local out = ""
    if isarray and n > 0 then
      -- check contiguous 1..n
      for i = 1, n do if v[i] == nil then isarray = false end end
    end
    if isarray and n > 0 then
      local parts = {}
      for i = 1, n do parts[i] = ser(v[i]) end
      out = "["..table.concat(parts, ",").."]"
    else
      -- sort keys by tostring
      local strs = {}
      for i = 1, table.getn(keys) do strs[i] = tostring(keys[i]) end
      -- simple insertion sort on keys by tostring
      for i = 2, table.getn(keys) do
        local kk = keys[i]; local j = i - 1
        while j >= 1 and tostring(keys[j]) > tostring(kk) do keys[j+1] = keys[j]; j = j - 1 end
        keys[j+1] = kk
      end
      local parts = {}
      for i = 1, table.getn(keys) do
        local k = keys[i]
        parts[i] = esc(tostring(k))..":"..ser(v[k])
      end
      out = "{"..table.concat(parts, ",").."}"
    end
    seen[v] = nil
    return out
  else
    return esc(tostring(v))
  end
end

local script = arg[1]
if arg[3] then pcall(loadpath, arg[3]) end
local outfile = arg[2]
rec = {}
local ok, err = pcall(loadpath, script)
if not ok then
  io.write("ERROR loading "..script..": "..tostring(err).."\n")
end
local hostcalls = rec
-- process tutorial steps: execute action functions with recording stubs
local tutorial = {}
if type(TutorialSteps) == "table" then
  for stepname, node in pairs(TutorialSteps) do
    local calls = {}
    if type(node) == "table" and type(node.action) == "function" then
      rec = {}
      pcall(node.action)
      calls = rec
    end
    tutorial[stepname] = {triggers = node.triggers, action_calls = calls}
  end
end
local function g(name) return env[name] end
local extra_names = {
 "guestCreationDelay","guestCreationSpeedIncrease","minGuestsToCreate","maxGuestsToCreate",
 "useFloAsServer","useWineTable","numMoodBoosts","maxCoupleHappiness","numServers",
 "levelSetting1","config","parameters_to_log_on"
}
local extra = {}
for i = 1, table.getn(extra_names) do
  local v = g(extra_names[i])
  if v ~= nil then extra[extra_names[i]] = v end
end
local mgr = g("LManager")
local manager = {}
if type(mgr) == "table" then
  manager = {
    table_list = mgr.table_list,
    guest_list = mgr.guest_list,
    reseating_list = mgr.reseating_list,
    quinnEventList = mgr.quinnEventList,
    level_settings = mgr.level_settings,
    background_image = mgr.background_image
  }
end
local basicdump = {}
if arg[3] == "allglobals" then
  for k, v in pairs(env) do
    if type(v) == "string" or type(v) == "number" or type(v) == "table" or type(v) == "boolean" then
      basicdump[k] = v
    end
  end
end

-- execute command functions found in recorded constructor tables
local cmdfns = {}
local function collect(v, seen)
  if type(v) == "function" then table.insert(cmdfns, v)
  elseif type(v) == "table" and not seen[v] then
    seen[v] = true
    for k, val in pairs(v) do collect(val, seen); collect(k, seen) end
  end
end
for i = 1, table.getn(hostcalls) do collect(hostcalls[i].args[1], {}) end
local cmdrec = {}
for i = 1, table.getn(cmdfns) do
  rec = {}
  local ok,err = pcall(cmdfns[i]); if not ok then table.insert(rec, {name='__error__', args={tostring(err)}}) end
  for j = 1, table.getn(rec) do rec[j].src = i; table.insert(cmdrec, rec[j]) end
end

local top = {
  script = script,
  ok = ok,
  error = err,
  manager = manager,
  gameObject = g("gameObject"),
  levelSetting = g("levelSetting"),
  extra = extra,
  host_calls = hostcalls,
  command_calls = cmdrec,
  tutorial_steps = tutorial,
  allglobals = basicdump
}
local out = io.open(outfile, "w")
out:write(ser(top))
out:close()
io.write("WROTE "..outfile.." ok="..tostring(ok).."\n")
