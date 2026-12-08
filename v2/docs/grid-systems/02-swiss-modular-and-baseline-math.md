# 瑞士模块网格与基线网格精确数学推导（Josef Müller-Brockmann）

> 来源文献：Josef Müller-Brockmann《Grid Systems in Graphic Design / Raster Systeme für die Visuelle Gestaltung》（1981），瑞士国际主义排印风格（Swiss Style）的核心圣经。

## 1. 核心原则：一切网格从正文字号与行距出发

Josef Müller-Brockmann 指出：**绝不能先凭感觉乱画格子，再往格子里塞文字。** 真正稳固的平面网格必须以 **正文基线行距（Leading, 记为 $L$）** 作为垂直方向的原子单位，所有水平模块高度与行槽都必须是 $L$ 的精确整数倍。

## 2. 水平方向（栏宽与栏槽）计算公式

已知单页宽 $W$、左边距 $M_L$、右边距 $M_R$、栏数 $C$、栏槽宽 $G_c$：

$$\text{版心宽度 } W_{\text{type}} = W - M_L - M_R$$

$$\text{单栏宽度 } W_{\text{col}} = \frac{W_{\text{type}} - (C - 1) \cdot G_c}{C}$$

### 跨栏组合宽度公式（Span Width）

当图片、标题或卡片横跨 $k$ 栏（$1 \le k \le C$）时，精确宽度为：

$$W_{\text{span}}(k) = k \cdot W_{\text{col}} + (k - 1) \cdot G_c$$

**设计铁律**：任何跨越多个栏的元素，其左右边缘必须严丝合缝落在栏边界线上，**绝不能停在栏槽（Gutter）中间**。

### 栏槽宽度经验法则
- **印刷正文多栏**：栏槽 $G_c$ 通常等于正文行距的 **$1\times$ 至 $1.5\times$**（如 10pt/14pt 正文配 `4–6 mm` 或 `12–18 pt` 栏槽），确保读者视线不会误跨到下一栏。
- **UI / 网页 12 栏**：栏槽常用 `16px / 20px / 24px / 32px`（8px 基准倍数）。

## 3. 垂直方向（模块行高与基线吸附）严格公式

这是瑞士网格最精华、最容易算错的公式。设：
- 初始版心高度：$H_{\text{raw}} = H - M_T - M_B$
- 基线网格步进（正文行距）：$L$（例如 `12 pt ≈ 4.233 mm` 或 `4 mm` 或 `8 px`）
- 目标模块行数：$R$（例如 4 行、6 行、8 行）
- 行间水平槽高（以文本行数为单位）：$g$（Müller-Brockmann 强烈推荐 **$g = 1$ 行** 或 **$g = 2$ 行**，即行槽高度 $G_r = g \cdot L$）

### 精确推导步骤
1. 计算初始版心内最多容纳的基线总行数：
   $$N_{\text{max}} = \left\lfloor \frac{H_{\text{raw}}}{L} \right\rfloor$$
2. 扣除 $(R - 1)$ 条行槽占用的行数，反推每个模块（Grid Field）应包含的**整数文本行数 $n$**：
   $$n = \left\lfloor \frac{N_{\text{max}} - (R - 1) \cdot g}{R} \right\rfloor$$
3. 得到对齐基线后的**精确模块高度**与**精确版心高度**：
   $$H_{\text{row}} = n \cdot L, \quad G_r = g \cdot L$$
   $$H_{\text{snapped}} = \big(R \cdot n + (R - 1) \cdot g\big) \cdot L$$
4. 多余的微米级余数 $\Delta H = H_{\text{raw}} - H_{\text{snapped}}$ 应**全部归入地脚（下边距）**，即 $M_B' = M_B + \Delta H$。这样上边距与全部 $R$ 个模块、每一行文字基线都能达到 100% 严丝合缝！

### 经典算例验证（InDesign / Illustrator 实操）
- 假设 A4 页面（`210×297 mm`），正文行距 $L = 12\text{ pt} = 4.233\text{ mm}$，希望排 $R = 4$ 行模块，行槽 $g = 1$ 行（`12 pt`），每模块放 $n = 10$ 行文字（`120 pt`）：
  $$H_{\text{snapped}} = (4 \times 10 + 3 \times 1) \times 12\text{ pt} = 43 \times 12\text{ pt} = 516\text{ pt} \approx 182.03\text{ mm}$$
- 此时任意两栏并排的文字底线、图片底边与图注基线在整本画册中全部精准对齐。

## 4. 图片与文字在模块网格中的光学对齐法则

- **图片顶边对齐字母大写高（Cap Height）而非基线**：若文字从某模块第 1 行开始，同模块并排图片的**上边缘应与第一行文字的大写字母顶部齐平**，**下边缘应与最后一行文字的基线（Baseline）齐平**。这是 Josef Müller-Brockmann 在《Grid Systems》中反复强调的光学对齐细节，能瞬间消除「图比字高一截」的廉价感。
- **典型网格字段数**：
  - **8 格（2×4 / 4×2）**：简洁展览海报、画册封面、双栏宣传单。
  - **20 格（4×5）**：图文均衡的产品画册与品牌手册。
  - **32 格（4×8 / 8×4）或 48 格（6×8）**：高信息密度年报、综合目录、学术展板。
