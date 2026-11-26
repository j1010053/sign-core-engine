# 語義與語用操作目錄

先完成[語義角色](../lang-course/10-semantic-role.md)、[realization](../lang-course/11-realization.md)與[when](../lang-course/21-when.md)。這裡使用已有的完整語言做三個單概念實驗：

1. [語義極性](01-polarity.md)
2. [語用語力](02-force.md)
3. [語體與形式](03-register.md)

在 repository 根目錄複製來源成為自己的檔案；後續三篇持續編輯此檔：

```powershell
Copy-Item tutorials/sem-prag-encoding/encoding.lang my-encoding.lang
```

[encoding.lang](encoding.lang) 宣告 Give、speaker、book 與各個合法 domain。所有輸入由 CLI 旗標提供，不需修改 Rust 情境清單。這個模型以作者宣告的規則編碼語義／語用，沒有自動推論語境或選義。
