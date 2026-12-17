package main

import (
	"bufio"
	"embed"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"syscall"
)

//go:embed connect.html
var connectHTML string

//go:embed bundle
var helpers embed.FS

type Connect struct {
	app    *App
	mu     sync.Mutex
	stop   io.WriteCloser
	stream int
	folder string
}

func (c *Connect) prepare() error {
	if c.folder != "" {
		return nil
	}
	root, err := os.UserCacheDir()
	if err != nil {
		return err
	}
	path, err := os.MkdirTemp(root, "orbit-connect-")
	if err != nil {
		return err
	}
	err = fs.WalkDir(helpers, "bundle", func(name string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		dst := filepath.Join(path, filepath.FromSlash(name))
		if d.IsDir() {
			return os.MkdirAll(dst, 0700)
		}
		b, err := helpers.ReadFile(name)
		if err != nil {
			return err
		}
		return os.WriteFile(dst, b, 0600)
	})
	if err != nil {
		os.RemoveAll(path)
		return err
	}
	c.folder = path
	return nil
}

func (c *Connect) close() {
	c.cancel(0)
	if c.folder != "" {
		os.RemoveAll(c.folder)
	}
}

func (c *Connect) cancel(id int) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.stop != nil && (id == 0 || c.stream == id) {
		c.stop.Close()
		c.stop = nil
	}
}

func (c *Connect) send(id int, data any, done bool) {
	c.app.emit(map[string]any{"type": "connect", "id": id, "data": data, "done": done})
}

func (c *Connect) start(id int, op, arg, pc string) {
	a := c.app
	a.mu.Lock()
	if a.busy {
		a.mu.Unlock()
		c.send(id, map[string]string{"error": "Another operation is still running."}, true)
		return
	}
	a.busy = true
	a.mu.Unlock()
	go func() {
		err := c.execute(id, op, arg, pc)
		a.mu.Lock()
		a.busy = false
		a.mu.Unlock()
		var result any
		if err != nil {
			result = map[string]string{"error": err.Error()}
		}
		c.send(id, result, true)
	}()
}

func (c *Connect) execute(id int, op, arg, pc string) error {
	if err := c.prepare(); err != nil {
		return err
	}
	py, err := exec.LookPath("python.exe")
	if err != nil {
		return errors.New("Install Python 3.9 or later and Windows OpenSSH Client.")
	}
	cmd := exec.Command(py, "-I", "-B", "-u", filepath.Join(c.folder, "bundle", "app", "orbit.py"))
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: 0x08000000}
	input, err := cmd.StdinPipe()
	if err != nil {
		return err
	}
	defer input.Close()
	output, err := cmd.StdoutPipe()
	if err != nil {
		return err
	}
	c.mu.Lock()
	c.stop = input
	c.stream = id
	c.mu.Unlock()
	defer c.cancel(id)
	if err = cmd.Start(); err != nil {
		return err
	}
	if err = json.NewEncoder(input).Encode(map[string]string{"op": op, "arg": arg, "pc": pc}); err != nil {
		input.Close()
		cmd.Wait()
		return err
	}
	scan := bufio.NewScanner(output)
	scan.Buffer(nil, 8<<20)
	seen := false
	for scan.Scan() {
		var obj map[string]any
		if json.Unmarshal(scan.Bytes(), &obj) != nil {
			continue
		}
		seen = true
		c.send(id, obj, false)
	}
	if err = scan.Err(); err != nil {
		input.Close()
		output.Close()
	}
	wait := cmd.Wait()
	if err != nil {
		return err
	}
	if !seen && wait != nil {
		return errors.New("Connection failed. Check Python, OpenSSH and headset Wi-Fi.")
	}
	if wait != nil && (op == "mirror" || op == "monitor") {
		return errors.New("Live session ended. Check the connection and reopen the view.")
	}
	return nil
}

// Sessions are local to this Windows account. Accept numeric telemetry only.
func history(data string) (string, error) {
	home, err := os.UserConfigDir()
	if err != nil {
		return "", err
	}
	dir := filepath.Join(home, "Orbit Connect", "Sessions")
	if err = os.MkdirAll(dir, 0700); err != nil {
		return "", err
	}
	if data != "" {
		var rows []map[string]*float64
		if len(data) > 2<<20 || json.Unmarshal([]byte(data), &rows) != nil || len(rows) == 0 || len(rows) > 3600 || rows[0]["t"] == nil {
			return "", errors.New("Invalid recording")
		}
		name := fmt.Sprintf("%.0f.json", *rows[0]["t"])
		if strings.ContainsAny(name, "/\\") {
			return "", errors.New("Invalid session")
		}
		if err = os.WriteFile(filepath.Join(dir, name), []byte(data), 0600); err != nil {
			return "", err
		}
	}
	files, _ := filepath.Glob(filepath.Join(dir, "*.json"))
	if len(files) > 12 {
		files = files[len(files)-12:]
	}
	out := []json.RawMessage{}
	for _, file := range files {
		b, e := os.ReadFile(file)
		if e == nil && len(b) <= 2<<20 && json.Valid(b) {
			out = append(out, b)
		}
	}
	b, err := json.Marshal(out)
	return string(b), err
}
