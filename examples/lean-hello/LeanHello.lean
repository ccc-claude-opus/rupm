/-! # LeanHello
rupm 的 Lean 範例套件：安裝（`rupm install lean:lean-hello`）後
`import LeanHello` 就能用。 -/

namespace LeanHello

/-- 打招呼 -/
def greet : String := "Hello from lean-hello (installed via rupm)!"

/-- 加倍 -/
def double (n : Nat) : Nat := 2 * n

end LeanHello
