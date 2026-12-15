-- wrk: cada requisição pede um CEP sorteado da lista (todos existem na base).
local ceps = {}
for l in io.lines("/b/ceps8.txt") do ceps[#ceps + 1] = l end
math.randomseed(os.time())
request = function()
  return wrk.format("GET", "/cep/" .. ceps[math.random(#ceps)])
end
