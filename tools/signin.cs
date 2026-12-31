// Signs of life at a sign-in: when each window of our programs is first there, and first to be seen. Started by a task
// at the sign-in, written down when all are there or after two minutes.
using System; using System.IO; using System.Text; using System.Threading; using System.Runtime.InteropServices; using System.Diagnostics; using System.Collections.Generic;
class Look {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  static void Main(string[] a) {
    string[] names = { "Progman", "Shell_TrayWnd", "Dockt", "DocktNotch", "KashkoolBar", "SniptMain", "KeptHome", "KeptStart" };
    var there = new Dictionary<string, DateTime>(); var seen = new Dictionary<string, DateTime>(); var gone = new Dictionary<string, DateTime>();
    DateTime begun = DateTime.Now; int me = Process.GetCurrentProcess().SessionId;
    while ((DateTime.Now - begun).TotalSeconds < 75) {
      foreach (var n in names) {
        var h = FindWindowW(n, null);
        if (h != IntPtr.Zero && !there.ContainsKey(n)) there[n] = DateTime.Now;
        bool v = h != IntPtr.Zero && IsWindowVisible(h);
        if (v && !seen.ContainsKey(n)) seen[n] = DateTime.Now;
        if (!v && seen.ContainsKey(n) && !gone.ContainsKey(n)) gone[n] = DateTime.Now;
      }
      Thread.Sleep(10);
    }
    var all = Process.GetProcesses(); DateTime zero = DateTime.MaxValue; var lines = new List<KeyValuePair<DateTime, string>>();
    foreach (var p in all) { try { if (p.SessionId != me) continue; if (p.ProcessName == "winlogon") continue; if (p.StartTime < zero && p.ProcessName != "csrss" && p.ProcessName != "dwm" && p.ProcessName != "LogonUI" && p.ProcessName != "fontdrvhost") zero = p.StartTime;
        string n = p.ProcessName.ToLower(); if (n == "explorer" || n == "dockt" || n == "typt" || n == "snipt" || n == "kept" || n == "msedgewebview2" || n == "signin" || n == "sihost")
          lines.Add(new KeyValuePair<DateTime, string>(p.StartTime, "process " + n + " " + p.Id + " cpu " + (int)p.TotalProcessorTime.TotalMilliseconds + " ms, priority " + p.PriorityClass)); } catch { } }
    foreach (var n in there) lines.Add(new KeyValuePair<DateTime, string>(n.Value, "window  " + n.Key + " there"));
    foreach (var n in seen) lines.Add(new KeyValuePair<DateTime, string>(n.Value, "window  " + n.Key + " SEEN"));
    foreach (var n in gone) lines.Add(new KeyValuePair<DateTime, string>(n.Value, "window  " + n.Key + " hidden again"));
    lines.Sort((x, y) => x.Key.CompareTo(y.Key));
    var o = new StringBuilder(); foreach (var l in lines) o.AppendLine(String.Format("{0,8:0.00} s  {1}", (l.Key - zero).TotalSeconds, l.Value));
    File.WriteAllText(@"C:\signin\look.tmp", o.ToString()); File.Move(@"C:\signin\look.tmp", @"C:\signin\look.txt");
  }
}
