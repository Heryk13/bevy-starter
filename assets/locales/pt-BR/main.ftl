# Brazilian Portuguese. Same keys as en/main.ftl, which a test in src/i18n.rs checks.

## main menu

menu-new-game = Novo Jogo
menu-continue = Continuar
menu-load-game = Carregar
# multiplayer: begin
menu-find-server = Encontrar Servidor
# multiplayer: end
menu-settings = Opções
menu-credits = Créditos
menu-quit = Sair

## pause menu

pause-title = Pausado
pause-resume = Retomar
pause-save = Salvar
pause-load-game = Carregar
pause-settings = Opções
# multiplayer: begin
pause-open-to-lan = Abrir para LAN
pause-close-lan = Fechar LAN
# multiplayer: end
pause-quit-to-menu = Voltar ao Menu
pause-quit-to-desktop = Sair do Jogo

## dialogs

dialog-yes = Sim
dialog-no = Não
# multiplayer: begin
dialog-ok = OK
# multiplayer: end
dialog-quit-without-saving = Sair sem salvar?
dialog-overwrite-save = Sobrescrever este jogo salvo?
dialog-delete-save = Apagar este jogo salvo?
dialog-reset-controls = Restaurar todos os controles para o padrão?
# multiplayer: begin
notice-could-not-join = Não foi possível entrar nesse jogo.
notice-host-ended = O host encerrou o jogo.
notice-open-to-lan = Seu jogo está aberto para LAN. Amigos na sua rede podem entrar por Encontrar Servidor.
# multiplayer: end

## split screen

# split screen: begin
split-screen-question = Quem vai jogar com este controle?
split-screen-take-first-player = Controlar Jogador 1
split-screen-add-player = Adicionar Jogador 2
split-screen-cancel = Cancelar
# split screen: end

## overlays

overlay-close = Fechar

# multiplayer: begin
## find server

find-server-title = Encontrar Servidor
find-server-refresh = Atualizar
find-server-empty = Nenhum jogo encontrado na rede.
find-server-by-ip = Entrar por IP
find-server-join = Entrar
# multiplayer: end
credits-title = Créditos
credits-made-with = Feito com Bevy
settings-title = Opções
settings-fullscreen = Tela Cheia
settings-reduce-transparency = Reduzir Transparência
settings-volume = Volume
settings-language = Idioma
settings-page-general = Geral
settings-page-controls = Controles
controls-listening = Pressione uma tecla…
controls-cancel-hint = Esc cancela
controls-reset = Restaurar Padrões
action-move-forward = Mover para Frente
action-move-back = Mover para Trás
action-move-left = Mover para a Esquerda
action-move-right = Mover para a Direita
# camera: third-person: begin
action-swap-shoulder = Trocar de Ombro
# camera: third-person: end
# camera: isometric: begin
action-aim = Mirar
# camera: isometric: end
# camera: switch: begin
action-switch-camera = Trocar Câmera
# camera: switch: end

## save and load

save-game-title = Salvar Jogo
load-game-title = Carregar Jogo
save-new = Novo Salvamento
saves-none = Nenhum jogo salvo
save-incompatible = Jogo Salvo Incompatível
save-unreadable = Jogo Salvo Ilegível
save-unnamed = Sem Nome
save-autosave = Salvamento Automático
save-details = { $played } · { $age }
save-played = { $hours }h { $minutes }min jogados
age-seconds = há { $count }s
age-minutes = há { $count }min
age-hours = há { $count }h
age-days = há { $count }d
status-saved = Jogo salvo.
status-save-failed = Não foi possível salvar.
