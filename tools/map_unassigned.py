# -*- coding: utf-8 -*-
"""把符号库中「无分类归属」的符号，按 Unicode 块 + 名称规则映射到现有 67 个二级分类。

输出：
  未归属符号归属建议.csv    明细（每个符号一行）
  符影分类配置_含建议归类.json  可选：把建议内容并入分类配置（不覆盖原文件）
"""
import csv
import json
import os
import sys
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
CONF = os.path.join(HERE, '..', '符影分类配置.json')
SYM = os.path.join(HERE, '..', 'symbols.json')
OUT_CSV = os.path.join(HERE, '..', '未归属符号归属建议.csv')
OUT_CONF = os.path.join(HERE, '..', '符影分类配置_含建议归类.json')

L1 = {'文字数理': 1000, '图形图案': 1100, 'Emoji表情': 1200}
L2ID = {}


def norm(s):
    return s.replace('\ufe0e', '').replace('\ufe0f', '')


def uname(s):
    out = []
    for c in s:
        try:
            out.append(unicodedata.name(c))
        except ValueError:
            o = ord(c)
            if o == 9:
                out.append('CHARACTER TABULATION')
            elif o == 32:
                out.append('SPACE')
            else:
                out.append('UNNAMED-%04X' % o)
    return ' + '.join(out)


WEATHER_WORDS = ('SUN', 'CLOUD', 'RAIN', 'SNOW', 'UMBRELLA', 'COMET', 'THUNDER',
                 'LIGHTNING', 'FOG', 'WIND', 'TORNADO', 'DRIZZLE', 'SNOWFLAKE',
                 'CYCLONE', 'DROPLET', 'WATER WAVE', 'HIGH VOLTAGE', 'THERMOMETER',
                 'FOGGY', 'WINDY')

OTHER_SCRIPTS = ('OSAGE', 'OLD ITALIC LETTER', 'CARIAN', 'ARAMAIC', 'JAVANESE', 'LYCIAN',
                 'LYDIAN', 'PHOENICIAN', 'UGARITIC', 'DESERET', 'SHAVIAN')


def classify(s):
    """返回 (二级分类, 依据, 置信度)。依据说明归入理由。"""
    o = ord(s[0])
    nm = uname(s)

    # ---- 数学字母数字（1D400-1D7FF）----
    if 0x1D400 <= o <= 0x1D6A7:
        return '英文字母', '数学字母数字-拉丁', '中'
    if 0x1D6A8 <= o <= 0x1D7CB:
        return '希腊符号', '数学字母数字-希腊', '中'
    if 0x1D7CE <= o <= 0x1D7FF:
        return '数学符号', '数学字母数字-数字', '中'

    # ---- 名称优先规则（先于区块判断）----
    if 'HANGUL' in nm and 'HALFWIDTH' not in nm and 'FULLWIDTH' not in nm:
        return '韩文符号', '谚文/韩文', '高'
    if any(w in nm for w in ('SNOWFLAKE', 'HIGH VOLTAGE')):
        return '天气符号', '天气类', '高'
    if len(s) > 1 and s[1] in ('\u00b2', '\u00b3'):
        return '单位符号', '面积体积单位', '高'
    if 'COMBINING' in nm:
        if 'MACRON' in nm or 'OVERLINE' in nm:
            return '数学符号', '均值线', '中'
        return '标点符号', '声调/附加符号', '低'
    if 'CYRILLIC' in nm:
        return '拉丁扩展字符', '西里尔字母(小写大写体)', '低'
    if 'OGONEK' in nm or 'SMALL CAPITAL' in nm:
        return '拉丁扩展字符', '拉丁扩展/小型大写', '高'
    if any(w in nm for w in OTHER_SCRIPTS):
        return '杂项符号', '其他文字', '低'
    if len(s) > 1 and s[1] == '\ufe0f' and 0x1F300 <= o <= 0x1F5FF:
        pass  # 交给下方 emoji 规则

    # ---- 书信体符号（ℙ ℬ ℰ …）----
    if 0x2100 <= o <= 0x214F:
        if 'SYMBOL' in nm or 'TURNED' in nm or 'ACCOUNT' in nm or 'ADDRESSED' in nm:
            return '数学符号', '书信体符号-特殊', '中'
        return '英文字母', '书信体符号', '中'

    # ---- 制表符 ----
    if 0x2500 <= o <= 0x257F:
        return '线段符号', '制表符', '中'
    if 0x2580 <= o <= 0x259F:
        return '方形符号', '方块元素', '低'

    # ---- 箭头（补充箭头 A/B、杂项符号箭头）----
    if 0x2900 <= o <= 0x297F:
        return '箭头符号', '补充箭头B', '高'
    if 0x27F0 <= o <= 0x27FF:
        return '箭头符号', '补充箭头A', '高'
    if 0x2B00 <= o <= 0x2BFF:
        if 'STAR' in nm:
            return '星星符号', '杂项符号箭头-星', '高'
        return '箭头符号', '杂项符号箭头', '高'

    # ---- 数学运算符 ----
    if 0x2200 <= o <= 0x22FF:
        return '数学符号', '数学运算符', '高'
    if 0x2A00 <= o <= 0x2AFF:
        return '数学符号', '补充数学运算符', '高'
    if 0x27C0 <= o <= 0x27EF:
        if 'ARROW' in nm:
            return '箭头符号', '杂项数学符号-箭头', '高'
        return '数学符号', '杂项数学符号', '高'

    # ---- 杂项技术符号 ----
    if 0x2300 <= o <= 0x23FF:
        if 'CEILING' in nm or 'FLOOR' in nm:
            return '数学符号', '取整括号', '高'
        if 'BRACKET' in nm or 'BRACE' in nm:
            return '括号符号', '括号残件', '中'
        if 'CORNER' in nm:
            return '引号符号', '直角引号', '中'
        if 'CROP' in nm:
            return '技术符号', '裁剪标记', '中'
        return '技术符号', '杂项技术符号', '中'

    # ---- 杂项符号（天气/星座/八卦/其他）----
    if 0x2600 <= o <= 0x26FF:
        if any(w in nm for w in WEATHER_WORDS):
            return '天气符号', '天气类', '高'
        if any(w in nm for w in ('CONJUNCTION', 'OPPOSITION', 'NODE', 'PLANET',
                                 'ASTROLOGICAL', 'MOON', 'MERCURY', 'VENUS', 'MARS',
                                 'JUPITER', 'SATURN', 'URANUS', 'NEPTUNE', 'CERES',
                                 'PALLAS', 'JUNO', 'VESTA', 'EARTH')):
            return '星座符号', '占星/天体', '高'
        if 'TRIGRAM' in nm:
            return '图腾符号', '八卦', '高'
        if 'CHESS' in nm or 'CARD' in nm or 'DIE' in nm:
            return '杂项符号', '棋牌', '中'
        return '杂项符号', '杂项符号区其他', '低'

    # ---- 带圈字母数字补充 ----
    if 0x1F100 <= o <= 0x1F1FF:
        if 'LETTER' in nm:
            return '英文字母', '带圈字母补充', '高'
        return '数字序号', '带圈数字补充', '中'
    if 0x3200 <= o <= 0x33FF:
        if 'HANGUL' in nm or 'KOREAN' in nm:
            return '韩文符号', '带括号/圈韩文', '高'
        if 'SQUARE' in nm:
            return '单位符号', '方形单位组合', '高'
        return '中国符号', '带圈中日韩', '中'

    # ---- 图形 ----
    if 0x25A0 <= o <= 0x25FF:
        if 'ARC' in nm or 'CIRCLE' in nm:
            return '圆形符号', '几何图形-圆弧', '高'
        return '杂项符号', '几何图形其他', '低'
    if 0x2460 <= o <= 0x24FF:
        if 'LATIN' in nm:
            return '英文字母', '带圈字母', '高'
        return '数字序号', '带圈数字', '高'

    # ---- 标点/通用 ----
    if 0x2000 <= o <= 0x206F:
        if 'DASH' in nm or 'HYPHEN' in nm:
            return '标点符号', '破折号', '高'
        if 'PER' in nm or 'FRACTION' in nm:
            return '数学符号', '比例符号', '中'
        return '标点符号', '通用标点', '中'

    # ---- 上下标 ----
    if 0x2070 <= o <= 0x209F:
        return '上角标符号', '上下标', '中'

    # ---- 字母类 ----
    if 0x0250 <= o <= 0x02AF or 0x1D00 <= o <= 0x1D2B:
        return '拉丁扩展字符', '音标/小型大写', '中'
    if 0xFF00 <= o <= 0xFFEF:
        if 'LATIN' in nm:
            return '英文字母', '全角拉丁字母', '高'
        if 'HANGUL' in nm:
            return '韩文符号', '全角韩文', '高'
        return '标点符号', '全角标点', '低'
    if 0x2800 <= o <= 0x28FF:
        return '盲文符号', '盲文', '高'
    if 0x3400 <= o <= 0x9FFF or 0x3000 <= o <= 0x303F:
        return '中国符号', '中日韩字符', '中'
    if 0x0E00 <= o <= 0x0E7F or 0x0E80 <= o <= 0x0EFF or 0x1000 <= o <= 0x109F:
        return '杂项符号', '东南亚文字', '低'

    # ---- Emoji 图形 ----
    if 0x1F300 <= o <= 0x1F5FF:
        if any(w in nm for w in WEATHER_WORDS):
            return '天气符号', 'emoji-天气', '中'
        if any(w in nm for w in ('FIRE', 'STAR', 'MOON', 'MILKY')):
            return '动物与自然', 'emoji-自然', '中'
        return '动物与自然', 'emoji-自然', '低'
    if 0x1F900 <= o <= 0x1FAFF:
        if 'PLANET' in nm:
            return '星座符号', '行星', '高'
        return '动物与自然', 'emoji-自然', '低'

    # ---- 单位/其他 ----
    if 'SQUARED' in nm or 'CUBED' in nm:
        return '单位符号', '面积体积单位', '高'

    return '杂项符号', '兜底', '低'


def main():
    conf = json.load(open(CONF, encoding='utf-8'))
    sym = json.load(open(SYM, encoding='utf-8'))['symbols']
    chars = conf['字符信息']
    have = {norm(x) for v in chars.values() for x in v}

    for l1, names in conf['分类信息'].items():
        for i, n in enumerate(names):
            L2ID[n] = (L1[l1] + i, l1)

    unassigned = [(i, s, k) for i, (s, k) in enumerate(sym) if norm(s) not in have]

    rows = []
    seen = set()
    for idx, s, kw in unassigned:
        target, why, conf_lv = classify(s)
        dup = norm(s) in seen
        seen.add(norm(s))
        note = '同字符重复条目' if dup else ''
        if why == '其他文字':
            note = (note + '；' if note else '') + '建议新增分类：其他文字'
        rows.append({
            '序号': idx + 1, '符号': s,
            '码位': ' '.join('U+%04X' % ord(c) for c in s),
            'Unicode名称': uname(s), '关键词': kw,
            '建议二级分类': target, '建议一级分类': L2ID[target][1],
            '归入依据': why, '置信度': conf_lv,
            '备注': note,
        })

    # ---- 写明细 CSV ----
    cols = ['序号', '符号', '码位', 'Unicode名称', '关键词', '建议一级分类', '建议二级分类', '归入依据', '置信度', '备注']
    with open(OUT_CSV, 'w', encoding='utf-8-sig', newline='') as f:
        w = csv.DictWriter(f, fieldnames=cols, extrasaction='ignore')
        w.writeheader()
        w.writerows(rows)

    # ---- 统计 ----
    from collections import Counter, OrderedDict
    by = Counter(r['建议二级分类'] for r in rows)
    by1 = Counter(r['建议一级分类'] for r in rows)
    byconf = Counter(r['置信度'] for r in rows)
    print('无归属条目 %d，去重 %d' % (len(rows), len({norm(r['符号']) for r in rows})))
    print('\n一级分布:', dict(by1))
    print('置信度:', dict(byconf))
    print('\n--- 各二级分类新增量 ---')
    for k, v in by.most_common():
        print('  %-16s %4d   (现 %d -> %d)' % (k, v, len(chars[k]), len(chars[k]) + v))

    # ---- 并入配置（新文件，不覆盖原文件）----
    new_chars = {}
    used = set()
    for name in chars:
        add = []
        for r in rows:
            if r['建议二级分类'] == name and norm(r['符号']) not in used:
                add.append(r['符号'])
                used.add(norm(r['符号']))
        new_chars[name] = chars[name] + add

    out = {
        '_说明': ['在原配置基础上并入「未归属符号归属建议」的结果，未覆盖原文件。',
                '新增内容追加在各二级分类末尾，按原有顺序。',
                '如需回退，直接用原 符影分类配置.json。'],
        '一级分类ID': conf['一级分类ID'],
        '分类信息': conf['分类信息'],
        '字符信息': new_chars,
    }
    with open(OUT_CONF, 'w', encoding='utf-8') as f:
        f.write(json.dumps(out, ensure_ascii=False, indent=1))

    tot_before = sum(len(v) for v in chars.values())
    tot_after = sum(len(v) for v in new_chars.values())
    print('\n字符位置 %d -> %d（+%d）' % (tot_before, tot_after, tot_after - tot_before))
    print('写出 %s / %s' % (os.path.basename(OUT_CSV), os.path.basename(OUT_CONF)))


if __name__ == '__main__':
    main()
