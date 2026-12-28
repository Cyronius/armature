# Names the places in a crash log: read-crash.ps1 LOG target\symbols\BUILD\servoshell.exe (2026-12-27)
param($log, $exe)
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public class S { 
 [DllImport("dbghelp.dll",CharSet=CharSet.Ansi)] public static extern bool SymInitialize(IntPtr h,string p,bool i);
 [DllImport("dbghelp.dll")] public static extern uint SymSetOptions(uint o);
 [DllImport("dbghelp.dll",CharSet=CharSet.Ansi)] public static extern ulong SymLoadModuleEx(IntPtr h,IntPtr f,string i,string m,ulong b,uint s,IntPtr d,uint fl);
 [DllImport("dbghelp.dll")] public static extern bool SymFromAddr(IntPtr h,ulong a,out ulong d,IntPtr s);
 public static string N(ulong a){ IntPtr b=Marshal.AllocHGlobal(1200); for(int i=0;i<1200;i++) Marshal.WriteByte(b,i,0); Marshal.WriteInt32(b,0,88); Marshal.WriteInt32(b,80,1000); ulong d; string r=SymFromAddr((IntPtr)77,a,out d,b)?Marshal.PtrToStringAnsi(b+84)+"+0x"+d.ToString("x"):"?"; Marshal.FreeHGlobal(b); return r; } }
'@
[void][S]::SymSetOptions(0x2)
[void][S]::SymInitialize([IntPtr]77,(Split-Path $exe),$false)
$b=[S]::SymLoadModuleEx([IntPtr]77,[IntPtr]::Zero,$exe,$null,0x140000000,0,[IntPtr]::Zero,0)
Get-Content $log | % {
  if ($_ -match '^  0x([0-9a-f]+)$') { "$_  " + [S]::N(0x140000000 + [Convert]::ToUInt64($Matches[1], 16)) } else { $_ }
}
