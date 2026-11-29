# Japanese. Same keys as en/main.ftl, which a test in src/i18n.rs checks.
# A draft: not yet read by a native speaker.

## main menu

menu-new-game = はじめから
menu-continue = つづきから
menu-load-game = ロード
# multiplayer: begin
menu-find-server = サーバーを探す
# multiplayer: end
menu-settings = 設定
menu-credits = クレジット
menu-quit = 終了

## pause menu

pause-title = ポーズ
pause-resume = 再開
pause-save = セーブ
pause-load-game = ロード
pause-settings = 設定
# multiplayer: begin
pause-open-to-lan = LANに公開
pause-close-lan = LANを閉じる
# multiplayer: end
pause-quit-to-menu = タイトルへ戻る
pause-quit-to-desktop = ゲーム終了

## dialogs

dialog-yes = はい
dialog-no = いいえ
# multiplayer: begin
dialog-ok = OK
# multiplayer: end
dialog-quit-without-saving = セーブせずに終了しますか？
dialog-overwrite-save = このデータに上書きしますか？
dialog-delete-save = このデータを削除しますか？
dialog-reset-controls = すべての操作をデフォルトに戻しますか？
# multiplayer: begin
notice-could-not-join = そのゲームに参加できませんでした。
notice-host-ended = ホストがゲームを終了しました。
notice-open-to-lan = ゲームをLANに公開しました。同じネットワークの友達は「サーバーを探す」から参加できます。
# multiplayer: end

## split screen

# split screen: begin
split-screen-question = このコントローラーで誰が遊びますか？
split-screen-take-first-player = プレイヤー1を操作
split-screen-add-player = プレイヤー2を追加
split-screen-cancel = キャンセル
# split screen: end

## overlays

overlay-close = 閉じる

# multiplayer: begin
## find server

find-server-title = サーバーを探す
find-server-refresh = 更新
find-server-empty = ネットワーク上にゲームが見つかりません。
find-server-by-ip = IPで参加
find-server-join = 参加
# multiplayer: end
credits-title = クレジット
credits-made-with = Bevyで制作
settings-title = 設定
settings-fullscreen = フルスクリーン
settings-reduce-transparency = 透明度を下げる
settings-volume = 音量
settings-language = 言語
settings-page-general = 一般
settings-page-controls = 操作
controls-listening = キーを押してください…
controls-cancel-hint = Escでキャンセル
controls-reset = デフォルトに戻す
action-move-forward = 前進
action-move-back = 後退
action-move-left = 左へ移動
action-move-right = 右へ移動
# camera: third-person: begin
action-swap-shoulder = 肩を切り替え
# camera: third-person: end
# camera: isometric: begin
action-aim = エイム
# camera: isometric: end
# camera: switch: begin
action-switch-camera = カメラ切り替え
# camera: switch: end

## save and load

save-game-title = セーブ
load-game-title = ロード
save-new = 新規セーブ
saves-none = セーブデータがありません
save-incompatible = 互換性のないデータ
save-unreadable = 読み込めないデータ
save-unnamed = 名前なし
save-autosave = オートセーブ
save-details = { $played } · { $age }
save-played = プレイ時間 { $hours }:{ $minutes }
age-seconds = { $count }秒前
age-minutes = { $count }分前
age-hours = { $count }時間前
age-days = { $count }日前
status-saved = セーブしました。
status-save-failed = セーブできませんでした。
