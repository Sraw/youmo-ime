import Darwin

// place <new> <there>: the two change places in one step, so that nobody finds nothing there, or half of it: macOS drops an
// input method from the user's list when its app is gone for a moment. With nothing there it is only moved.
// place <new>: ends once all that was written on its disk is there to stay, or a power cut after the change could leave an
// app with its name and not its contents.
let paths = Array(CommandLine.arguments.dropFirst())
switch paths.count {
case 1:
    if sync_volume_np(paths[0], SYNC_VOLUME_FULLSYNC | SYNC_VOLUME_WAIT) == 0 { exit(0) }
case 2:
    if renamex_np(paths[0], paths[1], UInt32(RENAME_SWAP)) == 0 { exit(0) }
    if errno == ENOENT, renamex_np(paths[0], paths[1], UInt32(RENAME_EXCL)) == 0 { exit(0) }
default:
    exit(2)
}
perror("place")
exit(1)
