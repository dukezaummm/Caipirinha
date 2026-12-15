import re, pathlib
root = pathlib.Path(r"F:/Indio Six Menu")
def key(s):
    h = 14695981039346656037
    for c in s.encode('utf-8'):
        h ^= c; h = (h * 1099511628211) & 0xFFFFFFFFFFFFFFFF
    return "text.%016X" % h
new = {
 # menu groups
 "Character": "Personagem",
 "Vehicles": "Veículos",
 "NPCs & Allies": "NPCs e aliados",
 "Teleport & Camera": "Teleporte e câmera",
 "World & Environment": "Mundo e ambiente",
 "Settings & Extras": "Configurações e extras",
 "Attributes": "Atributos",
 "Player, attributes, wardrobe, animations and peds.": "Jogador, atributos, guarda-roupa, animações e personagens.",
 "Spawn any vehicle and change the one you're in.": "Gere qualquer veículo e modifique o que você está dirigindo.",
 "Command the peds around you and hire bodyguards.": "Comande os NPCs ao seu redor e contrate guarda-costas.",
 "Named places, waypoint, bookmarks and the free camera.": "Lugares nomeados, marcador no mapa, locais salvos e câmera livre.",
 "World, time and weather, visuals and missions.": "Mundo, tempo e clima, visuais e missões.",
 "Menu settings and addons.": "Configurações do menu e complementos.",
 "Jason's and Lucia's strength, cardio, melee stamina and focus levels, up to the maximum.": "Níveis de força, cardio, fôlego na luta corpo a corpo e foco do Jason e da Lucia, até o máximo.",
 "Position, colours, themes, language, hotkeys, clean recording mode, diagnostics.": "Posição, cores, temas, idioma, atalhos, modo de gravação limpa e diagnóstico.",
 "Pages added by other plugins that use the menu's addon API.": "Páginas adicionadas por outros plugins que usam a API de complementos do menu.",
 "Indio Six Menu v%s: untested game build %u (made for Xbox Series 1.0.2.1)": "Indio Six Menu v%s: versão do jogo não testada %u (feito para Xbox Series 1.0.2.1)",
 "Indio Six Menu v%s ready: %s opens the menu (pad: RB + d-pad left)": "Indio Six Menu v%s pronto: %s abre o menu (controle: RB + direcional esquerdo)",
 "Language saved: %s. Restart the game to apply it.": "Idioma salvo: %s. Reinicie o jogo para aplicar.",
 # attributes page
 "Whose attributes the rows below show and change.": "De quem são os atributos mostrados e alterados nas linhas abaixo.",
 "Lucia": "Lucia", "Jason": "Jason", "Both": "Ambos",
 "Health (Strength)": "Vida (Força)",
 "Cardio (Stamina)": "Cardio (Fôlego)",
 "Melee Stamina": "Fôlego corpo a corpo",
 "Focus": "Foco",
 "New Health (Strength)": "Nova Vida (Força)",
 "New Cardio (Stamina)": "Novo Cardio (Fôlego)",
 "New Melee Stamina": "Novo Fôlego corpo a corpo",
 "New Focus": "Novo Foco",
 "The attribute's level now, from 0 to 100, as the game keeps it (the phone's fitness app shows it as its level bars: 100 is the full level).": "O nível atual do atributo, de 0 a 100, como o jogo guarda (o app de treino do celular mostra em barras de nível: 100 é o nível cheio).",
 "Max All Attributes": "Maximizar todos os atributos",
 "Puts the four attributes of the chosen character at 100, the highest level. Save the game afterwards so it stays.": "Coloca os quatro atributos do personagem escolhido em 100, o nível máximo. Salve o jogo depois para manter.",
 "The value Apply Values sets this attribute to.": "O valor que Aplicar valores define para este atributo.",
 "Apply Values": "Aplicar valores",
 "Sets the four attributes of the chosen character to the values above.": "Define os quatro atributos do personagem escolhido com os valores acima.",
 "Attributes aren't available on this game build": "Atributos não disponíveis nesta versão do jogo",
 "Attributes: %d set, %d not confirmed by the game": "Atributos: %d aplicados, %d não confirmados pelo jogo",
 "Attributes applied. Save the game to keep them": "Atributos aplicados. Salve o jogo para mantê-los",
 "Lucia %d / Jason %d": "Lucia %d / Jason %d",
 "%d / 100": "%d / 100",
 "Português (Brasil)": "Português (Brasil)",
}
en_path = root/"data/locales/en-US.ini"
en = en_path.read_text(encoding='utf-8')
en_keys = set(l.split('=',1)[0] for l in en.splitlines() if '=' in l)
add_en = [f"{key(s)}={s}" for s in new if key(s) not in en_keys]
if add_en:
    en = en.rstrip('\n') + "\n# Indio Six Menu\n" + "\n".join(add_en) + "\n"
    en_path.write_text(en, encoding='utf-8', newline='\n')
parts = [root/f"traducao/ptbr_text_part_0{i}.txt" for i in range(5)] + [root/"traducao/ptbr_categories.txt"]
lines = []
for p in parts:
    lines += [l for l in p.read_text(encoding='utf-8-sig').splitlines() if l.strip()]
seen = {l.split('=',1)[0] for l in lines}
for s,t in new.items():
    k = key(s)
    if k in seen: lines = [l for l in lines if not l.startswith(k+'=')]
    lines.append(f"{k}={t}")
hdr = "# Indio Six Menu: português do Brasil. Traduz só funções e categorias; nomes de veículos, armas, lugares e personagens ficam no original.\n"
(root/"data/locales/pt-BR.ini").write_text(hdr + "\n".join(lines) + "\n", encoding='utf-8', newline='\n')
print("pt-BR entries:", len(lines), "new en:", len(add_en))
