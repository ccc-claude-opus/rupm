// Lean 呼叫的 C 函式（Main.lean 的 @[extern "native_json_get"]）
#include <lean/lean.h>
#include "cJSON.h"

// 從 JSON 字串取出 key 對應的字串值；不是字串或找不到時回傳空字串
LEAN_EXPORT lean_obj_res native_json_get(b_lean_obj_arg json, b_lean_obj_arg key) {
  cJSON *root = cJSON_Parse(lean_string_cstr(json));
  const cJSON *v = root ? cJSON_GetObjectItemCaseSensitive(root, lean_string_cstr(key)) : NULL;
  lean_obj_res out = lean_mk_string(cJSON_IsString(v) ? v->valuestring : "");
  cJSON_Delete(root);
  return out;
}
