# 标签 Id 与内置标签对照表

> [!NOTE]
>
> 本文是数据格式 v3 的标签规范。表格与 `src-tauri/src/domain/tag_registry.rs`
> 中的 `BUILTIN_NAMESPACES` / `BUILTIN_TAGS`、以及 `data/official` 的实际使用
> 三方一致，由 `src-tauri/tests/tag_registry_tests.rs` 强制校验；**修改任一处都必须同步其余两处**，否则测试会失败。

v3 起，数据文件只存标签的**稳定标识** `TagId`（`Uuid` 字符串），命名空间归属、
技术键 `value` 与 `zh-CN` / `en` / `ja` 显示名统一由 `TagRegistry` 提供。
`value` 仍然保留，但只用于与语言无关的场景（CSS 类名、搜索、调试），
不再直接展示给用户。

## UUID 生成规则

官方内置标签使用 **Uuid v5**，由固定种子派生，因此在不同实例、不同平台上完全一致：

```txt
ROOT    = v5(UUID_NAMESPACE_DNS, "wishes.gacha")
        = 841797eb-b4c4-5725-810d-a50dd0c17faa

命名空间 = v5(ROOT, "namespace:{name}")
标签     = v5(ROOT, "tag:{namespace}:{value}")
```

- `UUID_NAMESPACE_DNS` 是 RFC 4122 规定的 DNS 命名空间常量。
- `{name}` / `{namespace}` / `{value}` 均使用下面的技术键（小写 ASCII），
  与显示名无关。
- 用户创建的标签使用 **Uuid v7**（时间有序），持久化在
  `data/local/tag_registry.json`，内置标签不写入该文件。

## 内置命名空间

| UUID | 命名空间 | zh-CN | en | ja |
| :--- | :--- | :--- | :--- | :--- |
| `ea6bbc3e-5148-5608-85fe-0eb97560bcbe` | `game` | 游戏 | Game | ゲーム |
| `29bd2a12-629f-51aa-92e9-e2a514c9cdd7` | `type` | 类型 | Type | 種類 |
| `83f34857-b483-53eb-8e11-1a6270005d0d` | `rarity` | 稀有度 | Rarity | レアリティ |
| `7bfb0062-ab3e-581f-988b-3f5c0675d696` | `fate` | 命途 | Path | 運命 |
| `8e7baf7f-d9a3-5b01-a9a2-7cbae9b416bf` | `attribute` | 属性 | Attribute | 属性 |
| `59b383e5-951d-5a3d-ab26-ea2aa173bfbb` | `profession` | 武器类型 | Weapon Type | 武器種 |
| `b848db07-d6e4-5885-8299-c01851c1bbac` | `event` | 活动 | Event | イベント |

## 内置标签

共 36 个。其中 33 个当前被 `data/official` 使用；`event:standard`、
`event:fes`、`event:appoint` 为预留项——`event:standard` 已被卡组活动组作为键使用，
后两者供活动组编辑器与未来的自定义逻辑使用。

| UUID | 命名空间 | value | zh-CN | en | ja |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `caf9eec5-35d2-5464-938c-ea4a15b10705` | `game` | `genshin` | 原神 | Genshin Impact | 原神 |
| `f770207e-6742-5eba-8e87-42e2948abd37` | `game` | `starrail` | 崩坏：星穹铁道 | Honkai: Star Rail | 崩壊：スターレイル |
| `13203702-2d40-5fd6-b2da-d18d782258b6` | `type` | `character` | 角色 | Character | キャラクター |
| `c009861a-7e99-5e7b-8679-46b3f845db5e` | `type` | `weapon` | 武器 | Weapon | 武器 |
| `5ac41478-7d15-5a2c-a8fc-7004d89b2f64` | `type` | `light_cone` | 光锥 | Light Cone | 光円錐 |
| `673e76e0-54a2-525d-b7c1-6ce4bdeac10a` | `rarity` | `3` | 3 | 3 | 3 |
| `b06e7e59-0c44-5ec2-aa89-d1063b9fc4d4` | `rarity` | `4` | 4 | 4 | 4 |
| `dddf81c1-3a58-52b6-b0c0-0222e2588489` | `rarity` | `5` | 5 | 5 | 5 |
| `65e70eb7-b3d7-5c39-95ec-72275725ecb4` | `attribute` | `anemo` | 风 | Anemo | 風 |
| `d2a5716e-2c7c-5988-a87a-fd0c1757dbec` | `attribute` | `cryo` | 冰 | Cryo | 氷 |
| `383860ed-26ba-5dca-9489-43f40cd894a5` | `attribute` | `dendro` | 草 | Dendro | 草 |
| `357b255b-6087-57e9-8de3-23ec292b9f76` | `attribute` | `electro` | 雷 | Electro | 雷 |
| `97022187-9aea-5be6-9610-42467f66fccd` | `attribute` | `geo` | 岩 | Geo | 岩 |
| `64351dd2-9d12-56ec-81e1-1509bce39c20` | `attribute` | `hydro` | 水 | Hydro | 水 |
| `8f7600d4-53b1-5945-9516-735f9e824070` | `attribute` | `imaginary` | 虚数 | Imaginary | 虚数 |
| `935cbac4-f52d-5be2-a057-3191ac8c9ce6` | `attribute` | `physical` | 物理 | Physical | 物理 |
| `d4185f11-bfc6-5168-8a88-513c7f751533` | `attribute` | `pyro` | 火 | Pyro | 炎 |
| `654b6ac2-577a-5b6f-bc47-1b5941d2b096` | `attribute` | `quantum` | 量子 | Quantum | 量子 |
| `2166bb5a-ed55-5898-968e-51d47b1de71d` | `fate` | `abundance` | 丰饶 | Abundance | 豊穣 |
| `58a51325-4b67-539e-9e1b-6ac71ad236ca` | `fate` | `destruction` | 毁灭 | Destruction | 壊滅 |
| `302a5c36-ee3b-5286-81e7-0e28269a34f3` | `fate` | `elation` | 欢愉 | Elation | 愉悦 |
| `b8ac218d-6335-5a85-a306-8d84e2465c9c` | `fate` | `erudition` | 智识 | Erudition | 知恵 |
| `7ff57400-6102-5c7a-9b04-8e15669d100d` | `fate` | `harmony` | 同谐 | Harmony | 調和 |
| `28305d7a-2acb-55f1-b633-7c82faac4b59` | `fate` | `nihility` | 虚无 | Nihility | 虚無 |
| `b5847735-8de9-535b-a364-e06a8818257c` | `fate` | `preservation` | 存护 | Preservation | 存護 |
| `422402f2-3f19-5821-9904-3a518e00dde1` | `fate` | `remembrance` | 记忆 | Remembrance | 記憶 |
| `27ffeafb-0afa-53e5-953c-9303afbfb878` | `fate` | `the_hunt` | 巡猎 | The Hunt | 巡狩 |
| `dce32322-b194-5ec4-acc6-6e4b4ecbdbf0` | `profession` | `bow` | 弓 | Bow | 弓 |
| `cb36ad78-f70c-553d-9d85-e615a0be43ca` | `profession` | `catalyst` | 法器 | Catalyst | 法器 |
| `ce7c3b43-636b-55bf-bafd-cb223469644c` | `profession` | `claymore` | 双手剑 | Claymore | 両手剣 |
| `45919032-7940-5fea-8bda-d699c99c5d1c` | `profession` | `polearm` | 长柄武器 | Polearm | 長柄武器 |
| `50f6e98d-2387-5a99-88d6-5772a88f50e1` | `profession` | `sword` | 单手剑 | Sword | 片手剣 |
| `2ea0c51d-d106-5a5b-b97f-6a08499ec315` | `event` | `up` | 概率提升 | Increased Rate | 確率アップ |
| `5cd9dd53-f91f-5a10-95ba-5e7ee18f2a82` | `event` | `standard` | 常驻 | Standard | 常設 |
| `965e385e-98f0-56c8-ad69-0bd0c1d66ea2` | `event` | `fes` | 节日限定 | Festival Limited | フェス限定 |
| `9a77b12b-3735-5ad5-9ce8-ebbe388434eb` | `event` | `appoint` | 定轨 | Designated | 指定 |

## 使用与校验

- **数据文件**：`tags` 字段是 `TagId` 数组；卡组的 `event_groups` 以 `TagId` 为键，
  且键必须属于 `event` 命名空间。
- **加载器**：出现注册表中不存在的 `TagId` 视为**硬错误**，并报告所在文件。
- **前端**：启动时通过 `get_tag_registry` 拉取注册表快照，用于显示名、分组与 CSS 类名；
  标签编辑器修改卡片、卡组与条件上的标签。
- **用户标签**：`data/local/tag_registry.json` 只保存用户新增的命名空间与标签（含显示名）；
  新建标签通过 `register_tag_with_display`、新建命名空间通过 `register_namespace_with_display`：
  显示名可填写多语言（与卡片名称编辑一致），系统生成 Uuid v7 与 ASCII 技术键（`value` / 命名空间 `name`）；
  旧的 `register_tag` 保留兼容。标签 Id 为 Uuid v7，未填写当前语言显示名时前端回退到默认语言或 `value`。
- **漂移测试**：`tests/tag_registry_tests.rs` 会校验本文两张表、代码常量、
  `data/official` 三者一致，并校验每个常量的 Id 均等于其 v5 种子派生结果。
