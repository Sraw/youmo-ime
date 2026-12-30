import Darwin

// place <new> <there>: the two change places in one step, so that nobody finds nothing there, or half of it: macOS drops an
// input method from the user's list when its app is gone for a moment. With nothing there it is only moved.
let paths = Array(CommandLine.arguments.dropFirst())
guard paths.count == 2 else { exit(2) }
if renamex_np(paths[0], paths[1], UInt32(RENAME_SWAP)) == 0 { exit(0) }
if errno == ENOENT, renamex_np(paths[0], paths[1], UInt32(RENAME_EXCL)) == 0 { exit(0) }
perror("place")
exit(1)
