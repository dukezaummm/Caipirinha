# Tradução do menu para português do Brasil (pt-BR)

O menu de mod (antes chamado "Kerosene") agora se chama **Indio Six Menu**. É um trainer/mod menu de modo história do GTA VI.

## Formato
Cada linha de entrada é `chave=texto em inglês`. Gere UMA linha de saída para cada linha de entrada, na mesma ordem:
`chave=texto em português`

- Nunca altere a chave (tudo antes do primeiro `=`).
- Uma linha por entrada, sem linhas extras, sem comentários, sem aspas novas, sem quebras de linha dentro do valor.
- Arquivo UTF-8.

## Regras obrigatórias
1. **Preserve exatamente todos os placeholders de formatação**, na mesma ordem e quantidade: `%d`, `%s`, `%u`, `%.1f`, `%.0f`, `%02d`, `%lld`, `%zu`, `%%`, `%c` etc. Um placeholder errado derruba o jogo. Não adicione `%` novo; se precisar escrever "por cento" use a palavra.
2. **Não traduza nomes próprios**: nomes de carros, marcas, armas, modelos (ex.: Bravado Banshee, Sfb1000), personagens (Jason, Lucia, Cal...), lugares (Vice City, Leonida, Port Gellhorn, Grassrivers...), nomes de lojas e empresas fictícias, nomes de pessoas/créditos, URLs, nomes de arquivos e pastas (`settings.ini`, `mods\Kerosene\...` pode virar `mods\IndioSixMenu\...`), nomes de funções/natives em MAIÚSCULAS (CLEAR_AREA, SET_WEATHER_TYPE), teclas (F5, F9, Enter, Backspace, RB, LB, d-pad, Shift).
3. Toda menção ao nome do programa "Kerosene" vira **Indio Six Menu** (ex.: "Kerosene's addon API" -> "API de complementos do Indio Six Menu"). Exceção: créditos de autoria/licença ("by ...", "pull request #..", "github.com/...") podem manter o nome original do projeto quando citam a origem.
4. Tom profissional, claro e curto, como um menu de jogo bem traduzido. Rótulos de menu curtos (Title Case em inglês vira só primeira letra maiúscula em português, ex.: "Vehicle Options" -> "Opções do veículo"). Descrições em frases completas e naturais.
5. Sem travessão (—). Use vírgula, dois-pontos ou parênteses.
6. Se a linha for só um identificador técnico, código, número ou algo intraduzível, repita o valor original.

## Glossário (use sempre igual)
Player = Jogador | Vehicle = Veículo | Vehicle Spawner = Gerador de veículos | Spawn = Gerar | Despawn = Remover
Ped(s) = NPC(s) (quando for pessoa genérica) | Peds menu = Personagens | Bodyguards = Guarda-costas
God Mode = Modo Deus | No Ragdoll = Sem ragdoll | Noclip = Noclip | Invisibility = Invisibilidade
Wanted level = Nível de procurado | stars = estrelas | Waypoint = Marcador no mapa | Teleport = Teleportar | Bookmarks/Saved Locations = Locais salvos
Weapons = Armas | Loadout = Kit de armas | Infinite Ammo = Munição infinita | Explosive rounds = Balas explosivas
Wardrobe = Guarda-roupa | Body Shape = Forma do corpo | Outfit = Roupa/Visual | Looks = Visuais
Freecam = Câmera livre | Creator = Criador | Visuals = Visuais | ESP = ESP | Radar = Radar | Minimap = Minimapa | Blip = Ícone do mapa
World = Mundo | Time & Weather = Tempo e clima | Slow motion = Câmera lenta | Traffic = Trânsito | Density = Densidade | Gravity = Gravidade | Riot mode = Modo tumulto
Mission = Missão | Addons = Complementos | Menu Settings = Configurações do menu | Hotkeys = Atalhos | Theme = Tema | Diagnostics = Diagnóstico
Cash = Dinheiro na mão | Bank = Banco | Stash = Esconderijo | Wallet = Carteira
Focus = Foco | Stamina = Fôlego | Health = Vida | Armor = Colete | Criminal Profile = Perfil criminal | Relationship = Relacionamento | Vitals = Sinais vitais
Repair = Consertar | Fuel = Combustível | Nitrous = Nitro | Paint = Pintura | Mods (vehicle) = Modificações | Tracker = Rastreador | Speedometer = Velocímetro | Presets = Predefinições
On/Off = Ligado/Desligado | Enabled/Disabled = Ativado/Desativado | Toggle = Alternar | Reset = Redefinir | Apply = Aplicar | Save = Salvar | Load = Carregar | Delete = Excluir | Search = Buscar | Nearest = Mais próximo
EXP (experimental) = EXP | N/A = N/D | Clean recording mode = Modo de gravação limpa
