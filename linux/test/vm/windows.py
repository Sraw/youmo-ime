#!/usr/bin/env python3
"""A window to type in, of the toolkit named: gtk3, gtk4, qt6, or web, a page for a browser on port 8123. What is in it is
in /tmp/said-<name> at each change. `low`: the cursor is at the foot of a full window.
`secret`: a full window whose lower half is a password's field; its text is said too, after a |.
`private`, of qt6: the field asks for nothing to be kept of it."""
import http.server
import os
import sys

name, low, secret = sys.argv[1], sys.argv[2:] == ["low"], sys.argv[2:] == ["secret"]
private = sys.argv[2:] == ["private"]
BEFORE = "\n" * 80 if low else ""


def said(text):
    with open(f"/tmp/said-{name}.new", "w") as out:
        out.write(text.lstrip("\n"))
    os.rename(f"/tmp/said-{name}.new", f"/tmp/said-{name}")


def gtk(version):
    import gi
    gi.require_version("Gtk", version)
    from gi.repository import Gtk

    def show(app):
        window, view = Gtk.ApplicationWindow(application=app, title=name), Gtk.TextView()
        scrolled = Gtk.ScrolledWindow()
        buffer = view.get_buffer()
        buffer.set_text(BEFORE)
        lower = Gtk.Entry(visibility=False, input_purpose=Gtk.InputPurpose.PASSWORD)

        def both(*_):
            said(buffer.get_text(*buffer.get_bounds(), False) + (f"|{lower.get_text()}" if secret else ""))
        buffer.connect("changed", both)
        lower.connect("changed", both)
        window.set_default_size(700, 400)
        halves = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, homogeneous=True)
        for half in [scrolled] + [lower] * secret:
            half.set_vexpand(True)
            half.set_hexpand(True)
            halves.add(half) if version == "3.0" else halves.append(half)
        for outer, inner in (window, halves), (scrolled, view):
            outer.add(inner) if version == "3.0" else outer.set_child(inner)
        if secret:
            window.maximize()
        if low:
            window.maximize()
            buffer.connect("changed", lambda b: view.scroll_mark_onscreen(b.get_insert()))
        if version == "3.0":
            window.show_all()
        window.present()
        view.grab_focus()

    app = Gtk.Application(application_id=f"io.github.sraw.youmo.test.{name}")
    app.connect("activate", show)
    app.run()


def qt():
    from PyQt6.QtCore import Qt
    from PyQt6.QtGui import QTextCursor
    from PyQt6.QtWidgets import QApplication, QLineEdit, QPlainTextEdit, QSizePolicy, QVBoxLayout, QWidget
    app, view = QApplication([name]), QPlainTextEdit(BEFORE)
    if private:
        view.setInputMethodHints(Qt.InputMethodHint.ImhSensitiveData)
    if secret:
        window, lower = QWidget(), QLineEdit(echoMode=QLineEdit.EchoMode.Password)
        halves = QVBoxLayout(window)
        for half in view, lower:
            half.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Expanding)
            halves.addWidget(half, 1)
            half.textChanged.connect(lambda *_: said(f"{view.toPlainText()}|{lower.text()}"))
        window.showMaximized()
        view.setFocus()
        app.exec()
        return
    view.textChanged.connect(lambda: said(view.toPlainText()))
    view.moveCursor(QTextCursor.MoveOperation.End)
    view.resize(700, 400)
    view.showMaximized() if low else view.show()
    view.setFocus()
    app.exec()


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = (b"<!doctype html><meta charset=utf-8><title>web</title><textarea autofocus rows=12 cols=60 oninput="
                b"\"fetch('/',{method:'POST',body:this.value})\"></textarea>")
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        said(self.rfile.read(int(self.headers["Content-Length"])).decode())
        self.send_response(204)
        self.end_headers()

    def log_message(self, *_):
        pass


said("")
if name == "web":
    # one at a time, so that a later one is not overtaken
    http.server.HTTPServer(("127.0.0.1", 8123), Page).serve_forever()
elif name == "qt6":
    qt()
else:
    gtk({"gtk3": "3.0", "gtk4": "4.0"}[name])
