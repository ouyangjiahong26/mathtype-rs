// MathTypeRs WPS 文字 add-in.
//
// All equation work is delegated to the local conversion bridge (mathtype-rs --serve).
// The add-in itself only reads the current selection, talks to the bridge over HTTP,
// and puts the result back into the document.
//
// Written in ES5 on purpose: the WPS embedded browser is an older Chromium build,
// where `fetch` promises can stay pending forever, so XMLHttpRequest is used instead.

// The discovery file the running bridge writes. It names the port the system
// assigned and the bearer token every request must carry; without it the add-in
// falls back to the fixed address of older bridge versions.
var BRIDGE_PROTOCOL = 2;
var BRIDGE_DISCOVERY_FILE = 'bridge.json';
var BRIDGE_LEGACY_BASE = 'http://127.0.0.1:8760';

// The address of the last resolved endpoint, for the messages shown to the user.
var BRIDGE_BASE = BRIDGE_LEGACY_BASE;

// The user data directory, stamped by the installer. An unstamped source copy
// asks the host for the same directory at run time.
var BRIDGE_DATA_DIR = '__MATHTYPE_RS_DATA_DIR__';

// Command the user has to run when the bridge is not reachable.
var BRIDGE_COMMAND = 'mathtype-rs --serve 0';

// The platform this copy was installed for. The install scripts replace the
// placeholder; a copy WPS loads straight from the source tree keeps it and gets
// the two-platform explanation below.
var BRIDGE_PLATFORM = '__MATHTYPE_RS_BRIDGE_PLATFORM__';

// The language of the user-facing text, chosen at install time from the system
// language and stamped by the install scripts. A copy WPS loads straight from the
// source tree keeps the placeholder and follows the host's UI language instead.
var ADDIN_LANGUAGE = '__MATHTYPE_RS_LANGUAGE__';

// The text the add-in shows the user, per language. Keys are dot-separated ids;
// values carry {name} placeholders that t() fills in. The ribbon labels live in
// ribbon.zh-CN.xml and ribbon.en-US.xml under the same group.* and cmd.* names.
var MESSAGES = {
  'zh-CN': {
    // Ribbon groups and command names, shared with ribbon.zh-CN.xml.
    'group.insert': '插入公式',
    'group.numbering': '编号',
    'group.edit': '编辑与转换',
    'group.document': '文档',
    'group.service': '服务',
    'cmd.insert_inline': '内联公式',
    'cmd.insert_display': '行间公式',
    'cmd.insert_numbered_right': '右编号公式',
    'cmd.insert_numbered_left': '左编号公式',
    'cmd.insert_chapter_break': '下一章',
    'cmd.insert_section_break': '下一节',
    'cmd.modify_break': '修改章节断点…',
    'cmd.cross_reference': '交叉引用',
    'cmd.number_equations': '公式编号设置',
    'cmd.edit_equation': '编辑公式',
    'cmd.copy_equation': '复制公式',
    'cmd.latex_to_equation': '转为公式',
    'cmd.equation_to_latex': '转为 LaTeX',
    'cmd.toggle_tex': '智能切换',
    'cmd.export_png': '导出 PNG',
    'cmd.format_equations': '格式化公式…',
    'cmd.batch_convert': '批量转换…',
    'cmd.export_html': '导出网页',
    'cmd.check_bridge': '检查转换服务',

    // Action phrases embedded in the sentences below.
    'act.insert_break': '插入编号复位段',
    'act.modify_break': '修改章节断点',
    'act.insert_crossref': '插入交叉引用',
    'act.convert': '转换公式',
    'act.number': '公式编号设置',
    'act.format': '格式化公式',
    'act.batch_convert': '批量转换',
    'act.export_html': '导出网页',

    // Why a command refuses to run while the host is busy.
    'busy.insert': '公式正在编辑器中编辑，请保存或取消后再插入。',
    'busy.insert_break': '公式正在编辑器中编辑，请保存或取消后再插入复位段。',
    'busy.modify_break': '公式正在编辑器中编辑，请保存或取消后再修改断点。',
    'busy.cross_reference': '公式正在编辑器中编辑，请保存或取消后再插入交叉引用。',
    'busy.insert_running_edit': '插入公式或编号复位正在进行，请完成后再编辑公式。',
    'busy.convert': '公式正在编辑器中编辑，请保存或取消后再转换公式。',
    'busy.toggle': '公式正在编辑器中编辑，请保存或取消后再切换公式。',
    'busy.export_png': '公式正在编辑器中编辑，请保存或取消后再导出 PNG。',
    'busy.number_equations': '公式正在编辑器中编辑，请保存或取消后再设置公式编号。',
    'busy.format_equations': '公式正在编辑器中编辑，请保存或取消后再格式化公式。',
    'busy.batch_convert': '公式正在编辑器中编辑，请保存或取消后再批量转换。',
    'busy.export_html': '公式正在编辑器中编辑，请保存或取消后再导出网页。',

    // Save-first prompts.
    'msg.save_risk_note': '注意：WPS 保存与另存会重写文档里的 MathType 公式对象，首次保存会包装对象并可能改写上下标，重新打开修改后再次保存可能丢失嵌入数据。保存前请先复制备份，需要继续在 WPS 里编辑时先用“批量转换…”生成 Office 原生公式副本。点“检查转换服务”可检查当前文档的公式对象。',
    'msg.save_before_action': '文档有未保存的修改（兼容模式打开也会这样标记）。\n{action}前请先保存文档（Ctrl+S）。\n如果保存后仍被标记为未保存，请另存为 Word 文档（.docx）后重试。',
    'msg.save_before_insert_break': '请先保存文档，再插入编号复位段。',
    'msg.save_before_modify_break': '请先保存文档，再修改章节断点。',
    'msg.save_before_edit_equation': '请先保存文档，再编辑公式对象。',
    'msg.save_before_copy_equation': '请先保存文档，再复制公式。',
    'msg.save_before_convert': '请先保存文档，再转换公式。',
    'msg.save_before_crossref': '请先保存文档，再执行“交叉引用”。',
    'msg.save_before_export_png': '请先保存文档，再执行“导出 PNG”。',
    'msg.save_before_number': '请先保存文档，再执行“公式编号设置”。',
    'msg.save_before_format': '请先保存文档，再执行“格式化公式”。',
    'msg.save_before_batch': '请先保存文档，再执行“批量转换”。',
    'msg.save_before_export_html': '请先保存文档。如果保存后仍提示未保存，请另存为 Word 文档（.docx）后重试，再执行“导出网页”。',

    // Prompts and their validation.
    'dialog.modify_break.operation': '修改什么：chapter（章号）/ section（节号）/ delete（删除断点）',
    'dialog.modify_break.invalid': '请输入 chapter（章号）、section（节号）或 delete（删除断点）。',
    'dialog.modify_break.chapter_value': '新的章号（1 起的整数）',
    'dialog.modify_break.section_value': '新的节号（1 起的整数）',
    'error.modify_break_value': '新值必须是 1 起的整数。',
    'dialog.crossref.target': '引用第几个编号公式？（数字，或 latest 表示最近一个）',
    'dialog.numbering.style': '编号格式：plain（纯序号）/ chapter（章.序号）/ section（章.节.序号）/ paragraph（按标题重排）',
    'dialog.format.scope': '范围：selection（选中的公式）/ document（全文档）',
    'dialog.format.source': '基准：preset（样式预设）/ clipboard（剪贴板里的公式）/ new-equation（新公式偏好）',
    'dialog.format.preset': '样式预设：default / classic / compact / large-print',
    'dialog.batch.format': '目标格式：latex / mathml / omath / png',

    // Web dialogs used by the WPS add-in, and the visible fallback when a host
    // cannot show window.prompt.
    'dialog.title': 'MathType-rs',
    'dialog.ok': '确定',
    'dialog.cancel': '取消',
    'dialog.unavailable_default': '当前宿主无法显示输入对话框，将按默认值继续：{detail}。是否继续？',
    'dialog.fallback.modify_break': '章号 1',
    'dialog.fallback.modify_chapter': '章号 1',
    'dialog.fallback.modify_section': '节号 1',
    'dialog.fallback.crossref': 'latest',
    'dialog.fallback.numbering': 'plain（纯序号）',
    'dialog.fallback.format': '全文档、preset、default',
    'dialog.fallback.batch': 'omath',
    'dialog.modify_break.title': '修改章节断点',
    'dialog.modify_break.operation_label': '修改什么',
    'dialog.modify_break.option_chapter': 'chapter（章号）',
    'dialog.modify_break.option_section': 'section（节号）',
    'dialog.modify_break.option_delete': 'delete（删除断点）',
    'dialog.modify_break.value_label': '新的章号或节号（1 起的整数）',
    'dialog.crossref.title': '交叉引用',
    'dialog.numbering.title': '公式编号设置',
    'dialog.numbering.style_label': '编号格式',
    'dialog.numbering.option_plain': 'plain（纯序号）',
    'dialog.numbering.option_chapter': 'chapter（章.序号）',
    'dialog.numbering.option_section': 'section（章.节.序号）',
    'dialog.numbering.option_paragraph': 'paragraph（按标题重排）',
    'dialog.format.title': '格式化公式',
    'dialog.format.scope_label': '范围',
    'dialog.format.scope_selection': 'selection（选中的公式）',
    'dialog.format.scope_document': 'document（全文档）',
    'dialog.format.source_label': '基准',
    'dialog.format.source_preset': 'preset（样式预设）',
    'dialog.format.source_clipboard': 'clipboard（剪贴板里的公式）',
    'dialog.format.source_new_equation': 'new-equation（新公式偏好）',
    'dialog.format.preset_label': '样式预设',
    'dialog.format.preset_default': 'default',
    'dialog.format.preset_classic': 'classic',
    'dialog.format.preset_compact': 'compact',
    'dialog.format.preset_large_print': 'large-print',
    'dialog.batch.title': '批量转换',
    'dialog.batch.format_label': '目标格式',
    'dialog.batch.option_latex': 'latex',
    'dialog.batch.option_mathml': 'mathml',
    'dialog.batch.option_omath': 'omath',
    'dialog.batch.option_png': 'png',
    'error.crossref_target': '请输入数字，或 latest 表示最近一个编号公式。',

    // Bridge and command failures.
    'error.bridge_unreachable': '无法连接本地转换服务 {base}。',
    'error.detail': '详细信息：{detail}',
    'hint.bridge_start.windows': '自启动项：HKCU 的 Run 键 MathTypeRsBridge，登录时启动转换桥。\n查询：Get-ItemProperty \'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\' MathTypeRsBridge\n手工排查：{command}',
    'hint.bridge_start.linux': '自启动项：systemd 用户单元 mathtype-rs-bridge.service，登录时启动转换桥。\n查询：systemctl --user status mathtype-rs-bridge\n手工排查：{command}',
    'hint.bridge_start.unknown': '自启动项：Windows 上是 HKCU 的 Run 键 MathTypeRsBridge，Linux 上是 systemd 用户单元 mathtype-rs-bridge.service。\n手工排查：{command}',
    'error.network': '网络错误',
    'error.bridge_failure': '转换服务返回错误。',
    'error.bridge_server': '转换服务返回服务器错误',
    'error.bridge_rejected': '转换服务拒绝了请求',
    'error.http_detail': '（HTTP {status}）。',
    'error.bridge_message': '转换服务返回错误：{message}',
    'error.equation_object_missing': '文档里没有可编辑的公式对象。\n刚插入的公式要先在 WPS 里保存文档（Ctrl+S），保存后再试一次。',
    'error.editor_unparseable': '编辑器返回了无法解析的结果：{message}',
    'error.document_switched_insert': '文档已切换，公式未插入。请回到原文档后重试。',
    'error.locate_previous_equation': '无法定位上一次插入的公式：{message}',
    'error.write_temp_snippet': '无法写入临时片段：{message}',
    'error.insert_equation': '无法插入公式：{message}',
    'error.read_document': '读取文档失败：{message}',
    'error.convert_unparseable': '转换服务返回了无法解析的结果：{message}',
    'error.close_failed_insert_break': '无法关闭文档，编号复位段未插入。请关闭文档后重试。',
    'error.close_failed_modify_break': '无法关闭文档，章节断点未修改。请关闭文档后重试。',
    'error.close_failed_crossref': '无法关闭文档，交叉引用未插入。请关闭文档后重试。',
    'error.no_numbered_equation': '文档里没有可用于交叉引用的编号公式。',
    'error.crossref_unparseable': '交叉引用返回了无法解析的结果：{message}',
    'error.crossref_unexpected': '交叉引用返回了意外的结果形态。',
    'error.write_back_document': '写回文档失败：{message}',
    'error.copy_create_failed': '无法创建文档副本，公式未进入编辑：{path}',
    'error.edit_not_started': '公式未进入编辑：{message}\n副本保留在：{path}',
    'error.close_failed_write_back': '无法关闭文档，编辑结果未写回。副本保留在：{path}',
    'error.switched_write_back': '文档已切换，编辑结果未写回。副本保留在：{path}',
    'error.write_back_kept_open': '编辑结果未写回，文档保持打开。副本保留在：{path}',
    'error.write_back_failed': '编辑结果无法写回：{path}\n副本保留在：{copy}',
    'error.read_edited_copy': '无法读取编辑后的副本，原文档未改动。副本保留在：{path}',
    'error.last_save_not_written': '编辑器最后一次保存未能写回，副本保留在：{path}\n\n{message}',
    'error.number_unparseable': '编号返回了无法解析的结果：{message}',
    'error.number_unexpected': '编号返回了意外的结果形态。',
    'error.write_numbered_failed': '写入编号后的文档失败：{message}\n路径：{path}',
    'error.format_unparseable': '格式化公式返回了无法解析的结果：{message}',
    'error.write_formatted_failed': '写入格式化后的文档失败：{message}\n路径：{path}',
    'error.no_format_total_zero': '没有找到可格式化的公式对象{skipped}，未写出文档。',
    'error.no_format_all_failed': '没有可写出的公式对象，全部 {total} 个失败。',
    'error.batch_unparseable': '批量转换返回了无法解析的结果：{message}',
    'error.batch_unexpected': '批量转换返回了意外的结果形态。',
    'error.write_converted_failed': '写入转换后的文档失败：{message}\n路径：{path}',
    'error.write_png_failed': '写入 PNG 失败：{message}\n路径：{path}',
    'error.write_html_failed': '写入网页失败：{message}\n路径：{path}',
    'error.document_location_unreadable': '无法读取文档路径或文件名：{message}\n请先保存文档，或另存为 Word 文档（.docx）后重试。',
    'error.replace_text_failed': '替换文本失败：{message}',

    // Results, notes and selection complaints.
    'msg.not_installed': '未安装',
    'msg.insertion_failed': '公式未插入。\n{message}',
    'msg.abandoned_no_temp': '\n\n编辑器结果也无法保存到临时文件，请重新插入。',
    'msg.abandoned_saved_to': '\n\n编辑器结果已保存到：{path}',
    'msg.docx_only_insert': '进程内插入只支持 Word 文档（.docx）。请把文档另存为 .docx 后再插入。',
    'msg.no_caret': '无法定位插入点，请将光标放在正文段落中再试。',
    'msg.health_ok': '转换服务正常（{base}）：{body}\n加载项版本：{version}',
    'msg.health_document_ok': '文档公式对象检查：{equations} 个，未发现 WPS 改写或嵌入数据丢失。',
    'msg.health_document_issues': '文档公式对象检查：{equations} 个公式对象中发现问题。',
    'msg.health_document_none': '文档公式对象检查：磁盘版本里没有 MathType 公式对象。',
    'msg.health_missing_embeddings': '第 {indices} 个公式对象缺少嵌入数据，只剩预览图，无法再编辑或转换。请从备份或 -converted.docx 等副本恢复。',
    'msg.health_wps_wrapped': '第 {indices} 个公式对象已被 WPS 重新包装。继续在 WPS 中修改并保存可能丢失嵌入数据，请先复制备份，或用“批量转换…”转为 Office 原生公式副本。',
    'msg.health_literal_scripts': '第 {indices} 个公式对象含字面 ^ 或 _，疑似被 WPS 改写，请在编辑器里核对并重新编辑。',
    'msg.health_disk_version': '当前文档有未保存修改，检查的是磁盘上的已保存版本。',
    'msg.health_check_failed': '文档公式对象检查失败：{message}',
    'msg.closed_document': '文档处于关闭状态，请手动打开：{path}\n（不要用 WPS“保存/另存”，那会重写整个文档并破坏 MathType 格式）',
    'msg.editing_equation': '正在编辑第 {index} 个公式',
    'msg.failure_copy_kept': '{message}\n\n副本保留在：{path}',
    'msg.equation_updated': '公式已更新。',
    'msg.writes_go_to_copy': '\n后续保存会写入副本：{copy}',
    'msg.pending_saves_at_end': '会话结束时仍有未写回的保存，副本保留在：{path}',
    'msg.select_object_copy': '请先点击选中一个 MathType 公式对象，再点“复制公式”。',
    'msg.select_object_edit': '请先点击选中一个 MathType 公式对象，再点“编辑公式”。',
    'msg.select_equation_or_latex': '请先选中一个公式对象或 LaTeX 文本，再执行“{command}”。',
    'msg.select_latex_only': '请先选中 LaTeX 文本，再执行“{command}”。',
    'msg.selection_is_equation': '选区已经是公式，不需要转换。',
    'msg.exported': '已导出：{path}',
    'msg.numbered_done': '已为 {count} 个公式编号（{style} 格式）。\n已另存为：{path}\n编号是 Word 域：在宿主里全选后按 F9 更新域即可重排。',
    'term.next_chapter': '下一章',
    'term.next_section': '下一节',
    'msg.break_inserted': '{kind}复位段已插入{ordinal}。',
    'msg.at_ordinal': '（第 {index} 个）',
    'msg.break_deleted': '章节断点已删除{ordinal}，更新域后编号重排。',
    'msg.break_changed_chapter': '断点已改为章号 {value}{ordinal}，更新域后编号重排。',
    'msg.break_changed_section': '断点已改为节号 {value}{ordinal}，更新域后编号重排。',
    'msg.crossref_inserted': '交叉引用已插入{name}。',
    'msg.name_paren': '（{name}）',
    'msg.no_equations_in_selection': '选区里没有公式对象。请先选中公式，或改用全文档。',
    'msg.skipped_paren': '（跳过 {count} 个没有公式流的对象）',
    'msg.skipped_note': '，跳过 {count} 个没有公式流的对象',
    'msg.format_scope_selection': '选中的 {count} 个公式',
    'msg.format_scope_document': '全文档',
    'msg.format_source_preset': '样式预设',
    'msg.format_source_clipboard': '剪贴板公式',
    'msg.format_source_new_equation': '新公式偏好',
    'msg.format_done': '格式化公式完成（{scope}，基准：{source}）：共 {total} 个，成功 {succeeded}，失败 {failed}{skipped}。\n已另存为：{path}{failures}{reopen}\n原文档未被修改。',
    'msg.copy_opened': '\n副本已在新窗口打开。',
    'msg.copy_open_failed': '\n无法自动打开副本，请手动打开：{path}',
    'msg.batch_done': '批量转换完成：共 {total} 个，成功 {succeeded}，失败 {failed}。\n已另存为：{path}{failures}{more}\n注意：整篇文档级转换。原文档未被修改。',
    'msg.batch_more_failures': '\n  …（其余见转换服务日志）',

    // Confirmations.
    'confirm.replace_edits': '文档里有编辑公式期间产生的修改，或会话开始前就没保存的修改。\n写回编辑结果会丢弃它们并重新打开，继续吗？',
    'confirm.unsaved_edit_start': 'WPS 显示文档有未保存的修改（兼容模式打开也会这样标记）。\n编辑公式会在写回时改用磁盘上的版本并重新打开，未保存的修改会丢弃。\n如果公式是刚插入的，请先选“取消”并保存文档（Ctrl+S），再双击编辑它。\n继续吗？',
    'confirm.disk_version': 'WPS 显示文档有未保存的修改（兼容模式打开也会这样标记）。\n{action}将以磁盘上的版本为准，未保存的修改不会出现在结果里。继续吗？'
  },
  'en-US': {
    // Ribbon groups and command names, shared with ribbon.en-US.xml.
    'group.insert': 'Insert Equation',
    'group.numbering': 'Numbering',
    'group.edit': 'Edit and Convert',
    'group.document': 'Document',
    'group.service': 'Service',
    'cmd.insert_inline': 'Inline Equation',
    'cmd.insert_display': 'Display Equation',
    'cmd.insert_numbered_right': 'Right-numbered Equation',
    'cmd.insert_numbered_left': 'Left-numbered Equation',
    'cmd.insert_chapter_break': 'Next Chapter',
    'cmd.insert_section_break': 'Next Section',
    'cmd.modify_break': 'Modify Chapter/Section Break…',
    'cmd.cross_reference': 'Cross-reference',
    'cmd.number_equations': 'Equation Numbering Settings',
    'cmd.edit_equation': 'Edit Equation',
    'cmd.copy_equation': 'Copy Equation',
    'cmd.latex_to_equation': 'Convert to Equation',
    'cmd.equation_to_latex': 'Convert to LaTeX',
    'cmd.toggle_tex': 'Toggle TeX',
    'cmd.export_png': 'Export PNG',
    'cmd.format_equations': 'Format Equations…',
    'cmd.batch_convert': 'Batch Convert…',
    'cmd.export_html': 'Export Web Page',
    'cmd.check_bridge': 'Check Conversion Service',

    // Action phrases embedded in the sentences below.
    'act.insert_break': 'inserting a numbering reset paragraph',
    'act.modify_break': 'modifying the chapter/section break',
    'act.insert_crossref': 'inserting a cross-reference',
    'act.convert': 'Converting the equations',
    'act.number': 'Numbering the equations',
    'act.format': 'Formatting the equations',
    'act.batch_convert': 'Running the batch conversion',
    'act.export_html': 'Exporting the web page',

    // Why a command refuses to run while the host is busy.
    'busy.insert': 'An equation is being edited in the editor. Save or cancel it before inserting.',
    'busy.insert_break': 'An equation is being edited in the editor. Save or cancel it before inserting a numbering reset paragraph.',
    'busy.modify_break': 'An equation is being edited in the editor. Save or cancel it before modifying the break.',
    'busy.cross_reference': 'An equation is being edited in the editor. Save or cancel it before inserting a cross-reference.',
    'busy.insert_running_edit': 'An insert or a numbering reset is running. Finish it before editing the equation.',
    'busy.convert': 'An equation is being edited in the editor. Save or cancel it before converting the equation.',
    'busy.toggle': 'An equation is being edited in the editor. Save or cancel it before toggling.',
    'busy.export_png': 'An equation is being edited in the editor. Save or cancel it before exporting the PNG.',
    'busy.number_equations': 'An equation is being edited in the editor. Save or cancel it before setting the equation numbering.',
    'busy.format_equations': 'An equation is being edited in the editor. Save or cancel it before formatting the equations.',
    'busy.batch_convert': 'An equation is being edited in the editor. Save or cancel it before running the batch conversion.',
    'busy.export_html': 'An equation is being edited in the editor. Save or cancel it before exporting the web page.',

    // Save-first prompts.
    'msg.save_risk_note': 'Caution: saving or saving as in WPS rewrites MathType equation objects in the document. The first save wraps objects and may rewrite scripts, and saving again after reopening and editing can drop the embedded data. Copy a backup before saving, and run Batch Convert first to make an Office native equation copy if you need to keep editing in WPS. Click Check Conversion Service to inspect the equation objects in the current document.',
    'msg.save_before_action': 'The document has unsaved changes (a document opened in compatibility mode is marked this way too).\nSave the document (Ctrl+S) before {action}.\nIf it is still marked unsaved after saving, save a copy as a Word document (.docx) and try again.',
    'msg.save_before_insert_break': 'Save the document before inserting a numbering reset paragraph.',
    'msg.save_before_modify_break': 'Save the document before modifying the chapter/section break.',
    'msg.save_before_edit_equation': 'Save the document before editing an equation object.',
    'msg.save_before_copy_equation': 'Save the document before copying the equation.',
    'msg.save_before_convert': 'Save the document before converting an equation.',
    'msg.save_before_crossref': 'Save the document before running Cross-reference.',
    'msg.save_before_export_png': 'Save the document before running Export PNG.',
    'msg.save_before_number': 'Save the document before running Equation Numbering Settings.',
    'msg.save_before_format': 'Save the document before running Format Equations.',
    'msg.save_before_batch': 'Save the document before running Batch Convert.',
    'msg.save_before_export_html': 'Save the document first. If it is still marked unsaved, save a copy as a Word document (.docx) and try again before running Export Web Page.',

    // Prompts and their validation.
    'dialog.modify_break.operation': 'What to change: chapter (the chapter number) / section (the section number) / delete (remove the break)',
    'dialog.modify_break.invalid': 'Enter chapter (the chapter number), section (the section number) or delete (remove the break).',
    'dialog.modify_break.chapter_value': 'New chapter number (an integer from 1 up)',
    'dialog.modify_break.section_value': 'New section number (an integer from 1 up)',
    'error.modify_break_value': 'The new value must be an integer from 1 up.',
    'dialog.crossref.target': 'Which numbered equation to reference? (a number, or latest for the most recent one)',
    'dialog.numbering.style': 'Numbering format: plain (sequence only) / chapter (chapter.sequence) / section (chapter.section.sequence) / paragraph (renumber by heading)',
    'dialog.format.scope': 'Scope: selection (the selected equations) / document (the whole document)',
    'dialog.format.source': 'Baseline: preset (a style preset) / clipboard (the equation on the clipboard) / new-equation (the new-equation preferences of the editor)',
    'dialog.format.preset': 'Style preset: default / classic / compact / large-print',
    'dialog.batch.format': 'Target format: latex / mathml / omath / png',

    // Web dialogs used by the WPS add-in, and the visible fallback when a host
    // cannot show window.prompt.
    'dialog.title': 'MathType-rs',
    'dialog.ok': 'OK',
    'dialog.cancel': 'Cancel',
    'dialog.unavailable_default': 'This host cannot show an input dialog. Continue with the default: {detail}?',
    'dialog.fallback.modify_break': 'chapter number 1',
    'dialog.fallback.modify_chapter': 'chapter number 1',
    'dialog.fallback.modify_section': 'section number 1',
    'dialog.fallback.crossref': 'latest',
    'dialog.fallback.numbering': 'plain (sequence only)',
    'dialog.fallback.format': 'whole document, preset, default',
    'dialog.fallback.batch': 'omath',
    'dialog.modify_break.title': 'Modify chapter and section break',
    'dialog.modify_break.operation_label': 'What to change',
    'dialog.modify_break.option_chapter': 'chapter (the chapter number)',
    'dialog.modify_break.option_section': 'section (the section number)',
    'dialog.modify_break.option_delete': 'delete (remove the break)',
    'dialog.modify_break.value_label': 'New chapter or section number (an integer from 1 up)',
    'dialog.crossref.title': 'Cross-reference',
    'dialog.numbering.title': 'Equation numbering',
    'dialog.numbering.style_label': 'Numbering format',
    'dialog.numbering.option_plain': 'plain (sequence only)',
    'dialog.numbering.option_chapter': 'chapter (chapter.sequence)',
    'dialog.numbering.option_section': 'section (chapter.section.sequence)',
    'dialog.numbering.option_paragraph': 'paragraph (renumber by heading)',
    'dialog.format.title': 'Format equations',
    'dialog.format.scope_label': 'Scope',
    'dialog.format.scope_selection': 'selection (the selected equations)',
    'dialog.format.scope_document': 'document (the whole document)',
    'dialog.format.source_label': 'Baseline',
    'dialog.format.source_preset': 'preset (a style preset)',
    'dialog.format.source_clipboard': 'clipboard (the equation on the clipboard)',
    'dialog.format.source_new_equation': 'new-equation (the new-equation preferences of the editor)',
    'dialog.format.preset_label': 'Style preset',
    'dialog.format.preset_default': 'default',
    'dialog.format.preset_classic': 'classic',
    'dialog.format.preset_compact': 'compact',
    'dialog.format.preset_large_print': 'large-print',
    'dialog.batch.title': 'Batch convert',
    'dialog.batch.format_label': 'Target format',
    'dialog.batch.option_latex': 'latex',
    'dialog.batch.option_mathml': 'mathml',
    'dialog.batch.option_omath': 'omath',
    'dialog.batch.option_png': 'png',
    'error.crossref_target': 'Enter a number, or latest for the most recent numbered equation.',

    // Bridge and command failures.
    'error.bridge_unreachable': 'Cannot reach the local conversion service at {base}.',
    'error.detail': 'Details: {detail}',
    'hint.bridge_start.windows': 'Autostart: the HKCU Run key MathTypeRsBridge starts the bridge at sign-in.\nCheck: Get-ItemProperty \'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\' MathTypeRsBridge\nManual check: {command}',
    'hint.bridge_start.linux': 'Autostart: the systemd user unit mathtype-rs-bridge.service starts the bridge at sign-in.\nCheck: systemctl --user status mathtype-rs-bridge\nManual check: {command}',
    'hint.bridge_start.unknown': 'Autostart: on Windows the HKCU Run key MathTypeRsBridge, on Linux the systemd user unit mathtype-rs-bridge.service.\nManual check: {command}',
    'error.network': 'Network error',
    'error.bridge_failure': 'The conversion service returned an error.',
    'error.bridge_server': 'The conversion service returned a server error',
    'error.bridge_rejected': 'The conversion service rejected the request',
    'error.http_detail': ' (HTTP {status}).',
    'error.bridge_message': 'The conversion service returned an error: {message}',
    'error.equation_object_missing': 'The document holds no editable equation object.\nAn equation inserted just now reaches the file only after you save the document (Ctrl+S) in WPS; save it, then try again.',
    'error.editor_unparseable': 'The editor returned a result that cannot be parsed: {message}',
    'error.document_switched_insert': 'The document has switched; the equation was not inserted. Return to the original document and try again.',
    'error.locate_previous_equation': 'Cannot locate the equation inserted last: {message}',
    'error.write_temp_snippet': 'Cannot write the temporary snippet: {message}',
    'error.insert_equation': 'Cannot insert the equation: {message}',
    'error.read_document': 'Cannot read the document: {message}',
    'error.convert_unparseable': 'The conversion service returned a result that cannot be parsed: {message}',
    'error.close_failed_insert_break': 'Cannot close the document; the numbering reset paragraph was not inserted. Close the document and try again.',
    'error.close_failed_modify_break': 'Cannot close the document; the chapter/section break was not changed. Close the document and try again.',
    'error.close_failed_crossref': 'Cannot close the document; the cross-reference was not inserted. Close the document and try again.',
    'error.no_numbered_equation': 'The document has no numbered equation to cross-reference.',
    'error.crossref_unparseable': 'The cross-reference returned a result that cannot be parsed: {message}',
    'error.crossref_unexpected': 'The cross-reference returned an unexpected result shape.',
    'error.write_back_document': 'Cannot write the document back: {message}',
    'error.copy_create_failed': 'Cannot create the copy of the document; the equation was not opened for editing: {path}',
    'error.edit_not_started': 'The equation was not opened for editing: {message}\nThe copy is kept at: {path}',
    'error.close_failed_write_back': 'Cannot close the document; the edited result was not written back. The copy is kept at: {path}',
    'error.switched_write_back': 'The document has switched; the edited result was not written back. The copy is kept at: {path}',
    'error.write_back_kept_open': 'The edited result was not written back; the document stays open. The copy is kept at: {path}',
    'error.write_back_failed': 'The edited result cannot be written back to {path}.\nThe copy is kept at: {copy}',
    'error.read_edited_copy': 'The edited copy cannot be read; the original document is unchanged. The copy is kept at: {path}',
    'error.last_save_not_written': 'The last save of the editor could not be written back. The copy is kept at: {path}\n\n{message}',
    'error.number_unparseable': 'The numbering command returned a result that cannot be parsed: {message}',
    'error.number_unexpected': 'The numbering command returned an unexpected result shape.',
    'error.write_numbered_failed': 'Cannot write the numbered document: {message}\nPath: {path}',
    'error.format_unparseable': 'The formatting command returned a result that cannot be parsed: {message}',
    'error.write_formatted_failed': 'Cannot write the formatted document: {message}\nPath: {path}',
    'error.no_format_total_zero': 'No formattable equation objects were found{skipped}; nothing was written.',
    'error.no_format_all_failed': 'No equation objects to write out; all {total} failed.',
    'error.batch_unparseable': 'The batch conversion returned a result that cannot be parsed: {message}',
    'error.batch_unexpected': 'The batch conversion returned an unexpected result shape.',
    'error.write_converted_failed': 'Cannot write the converted document: {message}\nPath: {path}',
    'error.write_png_failed': 'Cannot write the PNG: {message}\nPath: {path}',
    'error.write_html_failed': 'Cannot write the web page: {message}\nPath: {path}',
    'error.document_location_unreadable': 'Cannot read the document path or file name: {message}\nSave the document first, or save a copy as a Word document (.docx) and try again.',
    'error.replace_text_failed': 'Cannot replace the text: {message}',

    // Results, notes and selection complaints.
    'msg.not_installed': 'not installed',
    'msg.insertion_failed': 'The equation was not inserted.\n{message}',
    'msg.abandoned_no_temp': '\n\nThe editor result could not be saved to a temporary file either. Insert it again.',
    'msg.abandoned_saved_to': '\n\nThe editor result was saved to: {path}',
    'msg.docx_only_insert': 'In-process insertion supports Word documents (.docx) only. Save a copy as .docx before inserting.',
    'msg.no_caret': 'The insertion point cannot be located. Put the cursor in a body paragraph and try again.',
    'msg.health_ok': 'The conversion service is healthy ({base}): {body}\nAdd-in version: {version}',
    'msg.health_document_ok': 'Document equation check: {equations} equation objects, no WPS rewrite or missing embedded data found.',
    'msg.health_document_issues': 'Document equation check: problems found among {equations} equation objects.',
    'msg.health_document_none': 'Document equation check: the saved copy has no MathType equation objects.',
    'msg.health_missing_embeddings': 'Equation objects {indices} have no embedded data and only keep preview pictures, so they cannot be edited or converted. Restore them from a backup or a copy such as -converted.docx.',
    'msg.health_wps_wrapped': 'Equation objects {indices} were repackaged by WPS. Editing and saving again in WPS can drop their embedded data. Copy a backup first, or use Batch Convert to make an Office native equation copy.',
    'msg.health_literal_scripts': 'Equation objects {indices} contain literal ^ or _ characters that appear to come from a WPS rewrite. Check and edit them in the editor.',
    'msg.health_disk_version': 'The document has unsaved changes. The check inspected the saved copy on disk.',
    'msg.health_check_failed': 'Document equation check failed: {message}',
    'msg.closed_document': 'The document is closed. Open it manually: {path}\n(Do not use WPS Save or Save As: that rewrites the whole document and damages the MathType format.)',
    'msg.editing_equation': 'Editing equation {index}',
    'msg.failure_copy_kept': '{message}\n\nThe copy is kept at: {path}',
    'msg.equation_updated': 'The equation was updated.',
    'msg.writes_go_to_copy': '\nFurther saves are written to the copy: {copy}',
    'msg.pending_saves_at_end': 'Saves were still unwritten when the session ended. The copy is kept at: {path}',
    'msg.select_object_copy': 'Click a MathType equation object to select it first, then click "Copy Equation".',
    'msg.select_object_edit': 'Click a MathType equation object to select it first, then click "Edit Equation".',
    'msg.select_equation_or_latex': 'Select an equation object or LaTeX text first, then run {command}.',
    'msg.select_latex_only': 'Select LaTeX text first, then run {command}.',
    'msg.selection_is_equation': 'The selection already holds an equation; there is nothing to convert.',
    'msg.exported': 'Exported: {path}',
    'msg.numbered_done': 'Numbered {count} equations ({style} format).\nSaved as: {path}\nThe numbers are Word fields: select the whole document in the host and press F9 to update the fields and renumber.',
    'term.next_chapter': 'next chapter',
    'term.next_section': 'next section',
    'msg.break_inserted': 'The {kind} reset paragraph was inserted{ordinal}.',
    'msg.at_ordinal': ' (break {index})',
    'msg.break_deleted': 'The chapter/section break was deleted{ordinal}. Update the fields to renumber the equations.',
    'msg.break_changed_chapter': 'The break now sets the chapter number to {value}{ordinal}. Update the fields to renumber the equations.',
    'msg.break_changed_section': 'The break now sets the section number to {value}{ordinal}. Update the fields to renumber the equations.',
    'msg.crossref_inserted': 'The cross-reference was inserted{name}.',
    'msg.name_paren': ' ({name})',
    'msg.no_equations_in_selection': 'No equation objects in the selection. Select equations first, or use the whole document.',
    'msg.skipped_paren': ' (skipping {count} objects without an equation stream)',
    'msg.skipped_note': ', skipping {count} objects without an equation stream',
    'msg.format_scope_selection': 'the {count} selected equations',
    'msg.format_scope_document': 'the whole document',
    'msg.format_source_preset': 'style preset',
    'msg.format_source_clipboard': 'the clipboard equation',
    'msg.format_source_new_equation': 'new-equation preferences',
    'msg.format_done': 'Equations formatted ({scope}, baseline: {source}): {total} in total, {succeeded} succeeded, {failed} failed{skipped}.\nSaved as: {path}{failures}{reopen}\nThe original document was not modified.',
    'msg.copy_opened': '\nThe copy was opened in a new window.',
    'msg.copy_open_failed': '\nThe copy could not be opened automatically; open it manually: {path}',
    'msg.batch_done': 'Batch conversion finished: {total} in total, {succeeded} succeeded, {failed} failed.\nSaved as: {path}{failures}{more}\nNote: this converts the whole document. The original document was not modified.',
    'msg.batch_more_failures': '\n  ... (the remaining failures are in the conversion service log)',

    // Confirmations.
    'confirm.replace_edits': 'The document holds changes made while the equation was being edited, or changes that were already unsaved when the session started.\nWriting the edited result back discards them and reopens the document. Continue?',
    'confirm.unsaved_edit_start': 'WPS reports unsaved changes in the document (a document opened in compatibility mode is marked this way too).\nEditing the equation uses the version on disk at the write-back and reopens the document; unsaved changes are discarded.\nIf the equation was just inserted, choose Cancel, save the document (Ctrl+S), then double-click it again.\nContinue?',
    'confirm.disk_version': 'WPS reports unsaved changes in the document (a document opened in compatibility mode is marked this way too).\n{action} works on the version on disk; unsaved changes will not appear in the result. Continue?'
  }
};

// The language code the texts are looked up in. The stamped placeholder wins;
// otherwise the host's UI language decides, zh prefixes (all variants) reading
// the Chinese entries. Contexts without a navigator (Node test runs) get English.
function addinLanguage() {
  if (ADDIN_LANGUAGE.indexOf('__MATHTYPE_RS_') !== 0) return ADDIN_LANGUAGE;
  try {
    if (typeof navigator !== 'undefined' && navigator && navigator.language) {
      if (String(navigator.language).toLowerCase().indexOf('zh') === 0) return 'zh-CN';
      return 'en-US';
    }
  } catch (e) { /* fall through to English */ }
  return 'en-US';
}

// Look up one text in the current language and fill its {name} placeholders from
// params. A missing entry falls back to English, then to the key itself, so a
// gap shows up as the key instead of silently empty text.
function t(id, params) {
  var dictionary = MESSAGES[addinLanguage()] || MESSAGES['en-US'];
  var text = dictionary[id];
  if (text === undefined) text = MESSAGES['en-US'][id];
  if (text === undefined) return id;
  return text.replace(/\{([a-z_]+)\}/g, function (whole, name) {
    return params && Object.prototype.hasOwnProperty.call(params, name)
      ? String(params[name])
      : whole;
  });
}

// Where the bridge comes from on each platform, and how to check that entry.
// The unreachable message needs a next step, not just the manual command; the
// texts live in the language resources.
var BRIDGE_START_HINT_KEYS = {
  windows: 'hint.bridge_start.windows',
  linux: 'hint.bridge_start.linux'
};

function bridgeStartHint() {
  var key = BRIDGE_START_HINT_KEYS[BRIDGE_PLATFORM] || 'hint.bridge_start.unknown';
  return t(key, { command: BRIDGE_COMMAND });
}

// The add-in version. install.ps1 replaces the placeholder with the resolved
// workspace version in the installed copies; the untouched source copy reports
// itself as not installed.
var ADDIN_VERSION = '__MATHTYPE_RS_VERSION__';

function addinVersion() {
  return ADDIN_VERSION.indexOf('__MATHTYPE_RS_') === 0 ? t('msg.not_installed') : ADDIN_VERSION;
}

// ProgID of the equation OLE server. When it is registered, "插入公式" embeds
// an editable equation object instead of a flat picture.

// The JS Core exposes the application as `window.wps` (alias of `window.Application`).
function hostApp() {
  return window.wps || window.Application;
}

function bridgeDataDirectory() {
  if (BRIDGE_DATA_DIR.indexOf('__MATHTYPE_RS_') !== 0) return BRIDGE_DATA_DIR;
  var base = '';
  try { base = hostApp().Env.GetAppDataPath(); } catch (e) { base = ''; }
  if (!base) return '';
  if (!/[\\\/]$/.test(base)) base += base.indexOf('\\') >= 0 ? '\\' : '/';
  return base + 'mathtype-rs';
}

function bridgeDiscoveryPath() {
  var directory = bridgeDataDirectory();
  if (!directory) return '';
  if (!/[\\\/]$/.test(directory)) {
    directory += directory.indexOf('\\') >= 0 ? '\\' : '/';
  }
  return directory + BRIDGE_DISCOVERY_FILE;
}

// Read the discovery file the bridge writes. The host's FileSystem API is
// synchronous, so this is a plain function, not a callback. A missing or
// unreadable file, or one written by an older protocol, answers null.
function readBridgeDiscovery() {
  var path = bridgeDiscoveryPath();
  if (!path) return null;
  var text = null;
  try {
    var fs = hostApp().FileSystem;
    text = fs.readAsString ? fs.readAsString(path) : fs.readAsBinaryString(path);
  } catch (e) {
    return null;
  }
  if (!text) return null;
  var data = null;
  try { data = JSON.parse(text); } catch (e2) { return null; }
  if (!data || data.protocol !== BRIDGE_PROTOCOL) return null;
  if (typeof data.port !== 'number' || data.port <= 0 || data.port > 65535) return null;
  if (typeof data.token !== 'string' || !data.token) return null;
  return {
    base: 'http://127.0.0.1:' + data.port,
    token: data.token,
    staging: typeof data.staging === 'string' ? data.staging : ''
  };
}

// The endpoint to use now. Discovery wins; the fixed legacy address is the
// fallback for a bridge that predates the file.
function bridgeEndpoint() {
  var discovery = readBridgeDiscovery();
  if (discovery) {
    BRIDGE_BASE = discovery.base;
    return discovery;
  }
  BRIDGE_BASE = BRIDGE_LEGACY_BASE;
  return { base: BRIDGE_LEGACY_BASE, token: '' };
}

function bridgeEndpointKey(endpoint) {
  return endpoint.base + '\n' + endpoint.token;
}

// The directory the bridge and the add-in stage documents in. A document the
// bridge rewrites is copied here, and the temporary copy is one of the
// bridge's allowed paths.
function bridgeStagingDirectory() {
  // The running bridge names its per-user staging directory in the discovery file.
  // A legacy bridge has no such field and keeps the old shared temporary directory.
  var discovery = readBridgeDiscovery();
  if (discovery && discovery.staging) return discovery.staging;
  // A legacy bridge has no per-user staging directory. Write the copy directly in the
  // temporary root and register it before /activate; a new bridge always supplies staging.
  var dir = '';
  try { dir = hostApp().Env.GetTempPath(); } catch (e) { dir = ''; }
  return dir.replace(/[\\\/]+$/, '');
}

function bridgeStagingPath(extension) {
  var dir = bridgeStagingDirectory();
  var sep = dir.indexOf('\\') >= 0 ? '\\' : '/';
  return dir + sep + 'mathtype-rs-' + new Date().getTime() + extension;
}

function bridgeUnreachableMessage(detail) {
  return t('error.bridge_unreachable', { base: BRIDGE_BASE }) + '\n' +
    bridgeStartHint() + '\n\n' +
    t('error.detail', { detail: detail });
}

// Network errors have no status, HTTP errors carry one plus the bridge's own
// message. Keeping both on the error lets every command say which happened
// instead of blaming a stopped service for a 500.
function bridgeHttpError(status, body) {
  var error = new Error(body || ('HTTP ' + status));
  error.status = status;
  error.body = body || '';
  return error;
}

function bridgeNetworkError() {
  var error = new Error(t('error.network'));
  error.unreachable = true;
  return error;
}

function bridgeFailureMessage(error) {
  if (!error) return t('error.bridge_failure');
  if (error.unreachable) return bridgeUnreachableMessage(error.message);
  if (typeof error.status === 'number') {
    // A document the bridge cannot find the object in is the user's next step, not a
    // rejected request: the equation reaches the file only once the host saves it.
    if (error.status === 400 && /no equation object/i.test(error.body || '')) {
      return withSaveRisk(t('error.equation_object_missing'));
    }
    var title = error.status >= 500 ? t('error.bridge_server') : t('error.bridge_rejected');
    var detail = t('error.http_detail', { status: error.status });
    if (error.body) return title + detail + '\n\n' + error.body;
    return title + detail;
  }
  return t('error.bridge_message', { message: error.message || error });
}

// ---------------------------------------------------------------------------
// Bridge HTTP helpers (callback style, XMLHttpRequest only)
// ---------------------------------------------------------------------------

// XMLHttpRequest reports a network failure twice: readystatechange with status 0
// first, then `error` (or `timeout`). Answer the caller once, on the first
// terminal event, and treat status 0 as an unreachable bridge rather than HTTP 0.
function bridgeArm(xhr, onDone) {
  var settled = false;
  function finish(err, response) {
    if (settled) return;
    settled = true;
    onDone(err, response || null);
  }
  xhr.onreadystatechange = function () {
    if (xhr.readyState !== 4) return;
    if (xhr.status === 0) { finish(bridgeNetworkError(), null); return; }
    if (xhr.status === 200) { finish(null, xhr); return; }
    finish(bridgeHttpError(xhr.status, xhr.responseText), null);
  };
  xhr.onerror = function () { finish(bridgeNetworkError(), null); };
  xhr.ontimeout = function () { finish(bridgeNetworkError(), null); };
}

function bridgeText(err, response) {
  return response ? response.responseText : null;
}

// Send one request to the current endpoint with its bearer token.
//
// A 401 means the bridge restarted with a new token, and a connection failure
// can mean it restarted on a new port. Both re-read the discovery file, and
// only a changed endpoint is worth a second attempt.
// settings: { contentType, timeout, binary }; onDone(err, xhr).
function bridgeXhr(method, path, body, settings, onDone) {
  settings = settings || {};
  var attempts = 0;
  function send() {
    var endpoint = bridgeEndpoint();
    var previous = bridgeEndpointKey(endpoint);
    var xhr = new XMLHttpRequest();
    xhr.open(method, endpoint.base + path, true);
    if (settings.contentType) xhr.setRequestHeader('Content-Type', settings.contentType);
    if (endpoint.token) xhr.setRequestHeader('Authorization', 'Bearer ' + endpoint.token);
    if (settings.binary) xhr.overrideMimeType('text/plain; charset=x-user-defined');
    if (settings.timeout) xhr.timeout = settings.timeout;
    bridgeArm(xhr, function (err, response) {
      if (err && attempts === 0 && (err.status === 401 || err.unreachable)) {
        attempts += 1;
        if (bridgeEndpointKey(bridgeEndpoint()) !== previous) {
          send();
          return;
        }
      }
      onDone(err, response);
    });
    xhr.send(body);
  }
  send();
}

// GET a text resource. onDone(err, text).
function bridgeGet(path, onDone) {
  bridgeXhr('GET', path, null, {}, function (err, response) {
    onDone(err, bridgeText(err, response));
  });
}

// GET raw bytes as a binary string. onDone(err, binaryString).
function bridgeGetBinary(path, onDone) {
  bridgeXhr('GET', path, null, { binary: true }, function (err, response) {
    onDone(err, bridgeText(err, response));
  });
}

// POST a text body to /convert and receive text. onDone(err, text).
function bridgePostText(query, body, onDone) {
  bridgeXhr('POST', '/convert?' + query, body,
    { contentType: 'text/plain; charset=utf-8' }, function (err, response) {
      onDone(err, bridgeText(err, response));
    });
}

// POST a text body to /convert and receive raw bytes as a binary string.
// `charset=x-user-defined` makes the browser hand back each byte as one char.
// onDone(err, binaryString).
function bridgePostBinary(query, body, onDone) {
  bridgeXhr('POST', '/convert?' + query, body,
    { contentType: 'text/plain; charset=utf-8', binary: true }, function (err, response) {
      onDone(err, bridgeText(err, response));
    });
}

// Register the document a following file-level command names, so the bridge
// allows that path even when the document lives outside the home directory.
function bridgeRegister(path, onDone) {
  bridgeXhr('POST', '/document/register?path=' + encodeURIComponent(path), '',
    { contentType: 'text/plain; charset=utf-8', timeout: 30000 }, function (err) {
      onDone(err || null);
    });
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

function selectionLatex() {
  var sel = hostApp().Selection;
  var text = sel.Text;
  return text ? text : '';
}

// The selection when an insert starts: its range, the selected plain text
// without a trailing paragraph mark, and whether that text can seed the
// editor. A selected equation object is not text to seed from: the inline
// insert keeps its range while the editor stays open and removes it only once
// the editor commits.
function selectionSnapshot(app) {
  var sel = app.Selection;
  var start = 0;
  var end = 0;
  try { start = Number(sel.Start); } catch (e0) { start = 0; }
  try { end = Number(sel.End); } catch (e1) { end = start; }
  if (!isFinite(start)) start = 0;
  if (!isFinite(end)) end = start;
  var text = '';
  try { text = sel.Text; } catch (e2) { text = ''; }
  if (typeof text !== 'string') text = text == null ? '' : String(text);
  var hasEquation = selectedEquationForConversion(app) !== 0;
  if (!hasEquation) {
    var trailing = 0;
    while (trailing < text.length) {
      var ch = text.charAt(text.length - 1 - trailing);
      if (ch !== '\r' && ch !== '\n') break;
      trailing++;
    }
    if (trailing > 0) {
      text = text.substring(0, text.length - trailing);
      if (end - start >= trailing) end -= trailing;
      else end = start;
    }
  }
  if (end < start) end = start;
  var hasSelection = end > start;
  var plain = hasEquation ? '' : text;
  var selectable = hasSelection && !isBlank(plain);
  return {
    start: start,
    end: end,
    text: plain,
    seed: selectable ? plain : '',
    selectable: selectable,
    hasSelection: hasSelection,
    hasEquation: hasEquation
  };
}

function isBlank(s) {
  return !s || s.replace(/\s/g, '') === '';
}

function tempPath(extension) {
  var dir = '';
  try { dir = hostApp().Env.GetTempPath(); } catch (e) { dir = ''; }
  if (!dir) dir = '';
  // Append the separator the platform actually uses: GetTempPath returns a
  // Windows path on Windows hosts and a POSIX path on the Linux ones.
  if (dir && !/[\\\/]$/.test(dir)) dir += dir.indexOf('\\') >= 0 ? '\\' : '/';
  return dir + 'mathtype-rs-' + new Date().getTime() + extension;
}

function tempPngPath() {
  return tempPath('.png');
}

function stripExtension(name) {
  var dot = name.lastIndexOf('.');
  return dot > 0 ? name.substring(0, dot) : name;
}

// FullName may come back from the host with different case (Windows) or
// separators than the path captured at the start of the command.
function sameDocumentPath(one, other) {
  if (!one || !other) return false;
  var left = one.replace(/\\/g, '/');
  var right = other.replace(/\\/g, '/');
  if (/^[A-Za-z]:\//.test(left) || /^[A-Za-z]:\//.test(right)) {
    left = left.toLowerCase();
    right = right.toLowerCase();
  }
  return left === right;
}

function writeBinaryFile(path, data) {
  hostApp().FileSystem.writeAsBinaryString(path, data);
}

function removeTempFile(path) {
  try { hostApp().FileSystem.Remove(path); } catch (e) { /* the temp directory is not precious */ }
}

// ---------------------------------------------------------------------------
// Ribbon callbacks
// ---------------------------------------------------------------------------

// Icons for the ribbon buttons. WPS's `image` attribute only names built-in
// icons, so custom artwork reaches the ribbon through getImage, whose result is
// a path relative to the add-in root. One 32x32 PNG serves both sizes WPS
// draws: 32 px for large buttons and 16 px for normal ones.
var RIBBON_ICONS = {
  btnInsertInline: 'images/insert_inline.png',
  btnInsertDisplay: 'images/insert_display.png',
  btnInsertNumberedRight: 'images/insert_numbered_right.png',
  btnInsertNumberedLeft: 'images/insert_numbered_left.png',
  btnInsertChapterBreak: 'images/chapter_break.png',
  btnInsertSectionBreak: 'images/section_break.png',
  btnModifyBreak: 'images/modify_break.png',
  btnCrossReference: 'images/cross_reference.png',
  btnNumberEquations: 'images/numbering_settings.png',
  btnEditEquation: 'images/edit_equation.png',
  btnCopyEquation: 'images/copy_equation.png',
  btnEquationToLatex: 'images/to_latex.png',
  btnLatexToEquation: 'images/to_equation.png',
  btnToggleTex: 'images/toggle.png',
  btnExportPng: 'images/export_png.png',
  btnFormatEquations: 'images/format_equations.png',
  btnBatchConvert: 'images/batch_convert.png',
  btnExportHtml: 'images/export_html.png',
  btnCheckBridge: 'images/check_bridge.png'
};

function GetImage(control) {
  // WPS hands the control over with a capitalised Id; accept the lower-case
  // spelling too, as some builds use it.
  var id = control && (control.Id || control.id);
  return RIBBON_ICONS[id] || '';
}

// Called once when WPS finishes loading the add-in's ribbon.
// The single health probe issued here is the bridge log line that proves the
// add-in was loaded.
function OnAddinLoad(ribbonUI) {
  bridgeGet('/health?src=wps-addin', function (err, body) {
    if (err) {
      console.error('[MathTypeRs] bridge health probe failed: ' + err.message);
    } else {
      console.log('[MathTypeRs] bridge health probe ok: ' + body);
    }
  });
  registerActivationEvents();
  return true;
}

// ---------------------------------------------------------------------------
// Insert commands, modelled on MathType's tab: inline, display, numbered left
// and right. Each opens the desktop editor (through the bridge) for a new
// equation and inserts the result as a real equation OBJECT in MathType's own
// format (ProgID Equation.DSMT4, an MTEF stream inside a compound file plus a
// rendered preview), so MathType users can edit the same equations. Because the
// host cannot create such an object directly, the bridge answers with a
// one-paragraph docx and the host imports it at the caret; the document stays
// open, so unsaved edits are kept.
// ---------------------------------------------------------------------------

var inserting = false;

// The 1-based number of the paragraph the caret sits in, counted the way the host
// counts (document order, table cells included) — the same order the bridge's index
// walks, which is what lets it place an insertion by number alone.
function caretParagraphIndex(app) {
  var sel = app.Selection;
  var start = null;
  try { start = sel.Paragraphs.Item(1).Range.Start; } catch (e) { return 0; }
  if (start === null) return 0;
  var paragraphs = app.ActiveDocument.Paragraphs;
  var count = paragraphs.Count;
  for (var i = 1; i <= count; i++) {
    var paragraph;
    try { paragraph = paragraphs.Item(i); } catch (e2) { continue; }
    var paragraphStart = null;
    try { paragraphStart = paragraph.Range.Start; } catch (e3) { paragraphStart = null; }
    if (paragraphStart !== null && paragraphStart === start) return i;
  }
  return 0;
}

// The bridge answers an editor that ended with no equation as a 400 rejection.
// For an insert that is a cancel, not an error to report.
function composeEmptyResult(err) {
  if (!err || err.status !== 400) return false;
  return /editor produced no equation|编辑器没有产出公式/i.test(err.body || '');
}

// The bridge parses a request line of at most 8 KiB. Leave room for the method,
// the token and the version so a long selection cannot break /compose.
var COMPOSE_QUERY_LIMIT = 8000;

// POST /compose?token=... and answer the editor's final result. The token publishes
// every save the editor makes while it stays open, so a save reaches the document
// before the editor closes.
function bridgeCompose(token, seed, onDone) {
  var query = '/compose?token=' + encodeURIComponent(token);
  if (seed) {
    var encoded = encodeURIComponent(seed);
    if (query.length + '&seed='.length + encoded.length <= COMPOSE_QUERY_LIMIT) {
      query += '&seed=' + encoded;
    }
  }
  bridgeXhr('POST', query, '',
    { contentType: 'text/plain; charset=utf-8', timeout: 3600000 },
    function (err, response) {
      if (err) { onDone(err, null); return; }
      try {
        onDone(null, JSON.parse(response.responseText));
      } catch (e) {
        onDone(new Error(t('error.editor_unparseable', { message: (e && e.message ? e.message : e) })), null);
      }
    });
}

// The host's file API writes one byte per character. Encoding the composed LaTeX
// as UTF-8 keeps non-ASCII text readable in the kept file; ASCII is unchanged.
function utf8BinaryString(text) {
  try { return unescape(encodeURIComponent(text)); } catch (e) { return text; }
}

// The composed LaTeX is everything the user typed in the editor. Keep it on disk
// when the insertion is abandoned, so a switched document or kept edits do not
// lose it too.
function keepComposedLatex(latex) {
  var path = tempPath('.tex');
  try {
    writeBinaryFile(path, utf8BinaryString(latex));
    return path;
  } catch (e) {
    return null;
  }
}

function abandonedInsertionMessage(reason, latex) {
  var path = keepComposedLatex(latex);
  if (!path) return reason + t('msg.abandoned_no_temp');
  return reason + t('msg.abandoned_saved_to', { path: path });
}

// WPS rewrites MathType objects when it saves a document. Every prompt asking the
// user to save first carries this note so a backup is made before the rewrite.
function withSaveRisk(message) {
  return message + '\n' + t('msg.save_risk_note');
}

// Insert one equation object in the requested form.
// The bridge rewrites the file on disk, so an insert closes the document first and
// unsaved edits would be lost. Never offer to drop them: require a save and stop.
// A document opened in compatibility mode also reports itself unsaved.
function requireSavedDocument(doc, actionKey) {
  var saved = true;
  try { saved = doc.Saved !== false; } catch (e) { saved = true; }
  if (saved) return true;
  alert(withSaveRisk(t('msg.save_before_action', { action: t(actionKey) })));
  return false;
}

// A bookmark name unique in the open document: MathType's ZEqnNum prefix and a
// six-digit number, the range its own objects use.
function freshEquationBookmark(doc) {
  for (var attempt = 0; attempt < 20; attempt++) {
    var digits = String(100000 + Math.floor(Math.random() * 900000));
    var name = 'ZEqnNum' + digits;
    try {
      if (doc.Bookmarks && typeof doc.Bookmarks.Exists === 'function' && doc.Bookmarks.Exists(name)) continue;
    } catch (e) { /* no bookmark collection on this build */ }
    return { name: name, id: parseInt(digits, 10) };
  }
  var fallback = Date.now() % 1000000;
  return { name: 'ZEqnNum' + fallback, id: fallback };
}

// POST /snippet and answer with the one-paragraph docx bytes and the preview's
// baseline in EMU. `native` asks for an Office Math paragraph instead of the
// embedded equation object.
function bridgeSnippet(form, latex, bookmark, path, para, native, onDone) {
  var query = '/snippet?latex=' + encodeURIComponent(latex) +
    '&form=' + encodeURIComponent(form);
  if (native) query += '&native=1';
  if (bookmark) {
    query += '&bookmark=' + encodeURIComponent(bookmark.name) +
      '&id=' + bookmark.id;
  }
  if (path) query += '&path=' + encodeURIComponent(path);
  if (para) query += '&para=' + para;
  bridgeXhr('POST', query, '',
    { contentType: 'text/plain; charset=utf-8', timeout: 60000, binary: true },
    function (err, response) {
      if (err) { onDone(err, null); return; }
      var baseline = 0;
      try {
        baseline = parseInt(response.getResponseHeader('X-MathType-Baseline-EMU') || '0', 10) || 0;
      } catch (e) { baseline = 0; }
      onDone(null, { bytes: response.responseText, baseline: baseline });
    });
}

// A saved text may arrive as one byte per character; decode the UTF-8 the file holds.
function utf8FromBinaryString(binary) {
  try { return decodeURIComponent(escape(binary)); } catch (e) { return binary; }
}

function freshComposeBookmarkName() {
  return 'MTCompose' + Date.now() + Math.floor(Math.random() * 1000);
}

// The snippet one save produces: its docx bytes and, for numbered forms, the
// bookmark that wraps the number.
function fetchSnippet(form, latex, live, onDone) {
  var numbered = form === 'numbered-left' || form === 'numbered-right';
  var bookmark = numbered ? freshEquationBookmark(hostApp().ActiveDocument) : null;
  bridgeSnippet(form, latex, bookmark, live.path, live.para, live.native === true,
    function (err, snippet) {
      if (err) { onDone(err, null); return; }
      onDone(null, {
        bytes: snippet.bytes,
        baseline: snippet.baseline,
        numbered: numbered,
        bookmarkName: bookmark ? bookmark.name : null
      });
    });
}

// The 1-based paragraph holding a character position, with its live range.
function paragraphAtPosition(doc, position) {
  if (!doc || !doc.Paragraphs) return null;
  var count = 0;
  try { count = doc.Paragraphs.Count; } catch (e0) { return null; }
  for (var i = 1; i <= count; i++) {
    var paragraph = null;
    var range = null;
    try { paragraph = doc.Paragraphs.Item(i); } catch (e1) { continue; }
    try { range = paragraph.Range; } catch (e2) { continue; }
    var start = null;
    var end = null;
    try { start = range.Start; end = range.End; } catch (e3) { continue; }
    if (typeof start === 'number' && typeof end === 'number' && start <= position && position < end) {
      return { index: i, paragraph: paragraph, range: range, start: start, end: end };
    }
  }
  return null;
}

// Remove the live session's anchor but keep the equation it marks.
function dropComposeAnchor(live) {
  var doc = hostApp().ActiveDocument;
  try {
    if (!doc.Bookmarks || !doc.Bookmarks.Exists(live.bookmarkName)) return;
    doc.Bookmarks.Item(live.bookmarkName).Delete();
  } catch (e) { /* nothing to remove */ }
}

// Drop the live anchor. When the inline insert deferred removing a selected
// equation object until the editor finished, remove that original range after
// the inserted equation now; until then cancelling, an empty result, a blank
// live save or a failed import leaves the selected object in the document.
function commitComposeInsertion(live) {
  if (live.deferredSelection) {
    var doc = hostApp().ActiveDocument;
    var span = live.selectionEnd - live.selectionStart;
    var anchorEnd = null;
    try {
      if (doc && doc.Bookmarks && doc.Bookmarks.Exists(live.bookmarkName)) {
        anchorEnd = doc.Bookmarks.Item(live.bookmarkName).Range.End;
      }
    } catch (e) { anchorEnd = null; }
    if (anchorEnd !== null && span > 0) {
      try { doc.Range(anchorEnd, anchorEnd + span).Delete(); } catch (e1) { /* leave the object */ }
    }
  }
  dropComposeAnchor(live);
}

// Put the caret at the previous save's equation, deleting it first, so a later save
// replaces the equation instead of stacking another copy. The first save replaces
// the selected LaTeX text when there is one, and display or numbered forms create
// their own paragraph after the caret paragraph.
function selectComposeAnchor(live, onDone) {
  var app = hostApp();
  var doc = sameDocumentAsSession(app, { fullPath: live.fullPath });
  if (!doc) {
    onDone(new Error(t('error.document_switched_insert')), 0);
    return;
  }
  if (live.inserted) {
    try {
      var bookmark = doc.Bookmarks.Item(live.bookmarkName);
      var start = bookmark.Range.Start;
      bookmark.Range.Delete();
      try { bookmark.Delete(); } catch (e1) { /* already gone with its range */ }
      doc.Range(start, start).Select();
      onDone(null, start);
    } catch (e2) {
      onDone(new Error(t('error.locate_previous_equation', { message: (e2 && e2.message ? e2.message : e2) })), 0);
    }
    return;
  }
  try {
    // Only the inline form replaces the selected LaTeX text. A display or
    // numbered equation is a new paragraph after the caret paragraph, which
    // leaves the original text paragraph untouched.
    if (live.form === 'inline' && live.hasSelection && !live.selectionConsumed &&
      !live.deferredSelection) {
      doc.Range(live.selectionStart, live.selectionEnd).Delete();
      live.selectionConsumed = true;
    }
    var targetStart = live.selectionStart;
    if (live.form !== 'inline') {
      if (!live.paragraphCreated) {
        var target = null;
        if (live.para > 0) {
          try { target = doc.Paragraphs.Item(live.para); } catch (e3) { target = null; }
        }
        if (!target) {
          var at = paragraphAtPosition(doc, live.selectionStart);
          if (!at) throw new Error(t('msg.no_caret'));
          live.para = at.index;
          target = at.paragraph;
        }
        var paragraphEnd = target.Range.End;
        target.Range.InsertParagraphAfter();
        live.insertStart = paragraphEnd;
        live.equationPara = live.para + 1;
        live.paragraphCreated = true;
      }
      var equation = doc.Paragraphs.Item(live.equationPara);
      targetStart = equation.Range.Start;
    } else {
      live.equationPara = live.para;
    }
    live.insertStart = targetStart;
    doc.Range(targetStart, targetStart).Select();
    onDone(null, targetStart);
  } catch (e4) {
    if (!live.inserted) rollbackPendingComposeInsertion(live);
    onDone(new Error(t('error.insert_equation', { message: (e4 && e4.message ? e4.message : e4) })), 0);
  }
}

function markComposeAnchor(live, start, end) {
  try {
    if (end > start) {
      var doc = hostApp().ActiveDocument;
      doc.Bookmarks.Add(live.bookmarkName, doc.Range(start, end));
    }
  } catch (e) { /* the next save falls back to the caret */ }
}

// WPS returns a live view from Range.ParagraphFormat; Duplicate is the snapshot
// that can be assigned back after the host replaces the paragraph.
function duplicateParagraphFormat(format) {
  try {
    var duplicate = format.Duplicate;
    if (typeof duplicate === 'function') duplicate = duplicate.call(format);
    if (duplicate) return duplicate;
  } catch (e) { /* no duplicate on this host */ }
  return format;
}

// The paragraph format the inline insert is about to replace with a snippet
// paragraph: the host gives the imported paragraph its own properties, so the
// original paragraph's format has to be captured before the first save.
function captureParagraphFormat(doc, paragraphIndex, position) {
  try {
    var paragraph = null;
    if (paragraphIndex > 0) {
      try { paragraph = doc.Paragraphs.Item(paragraphIndex); } catch (e0) { paragraph = null; }
    }
    if (!paragraph) {
      var at = paragraphAtPosition(doc, position);
      if (at) paragraph = at.paragraph;
    }
    if (!paragraph) return null;
    var format = paragraph.Range.ParagraphFormat;
    return format ? duplicateParagraphFormat(format) : null;
  } catch (e) { return null; }
}

// The imported snippet is one paragraph. The host leaves the rest of an inline
// paragraph, or an extra empty paragraph for a display insert, after the snippet's
// paragraph mark, so mark the equation content and delete that mark to merge the
// remainder back into its own paragraph. The merged paragraph carries the snippet's
// properties, so an inline insert puts the original paragraph format back.
function settleComposeInsertion(live, doc, start) {
  var inserted = paragraphAtPosition(doc, start);
  if (!inserted) return;
  var contentEnd = inserted.end - 1;
  if (contentEnd < start) contentEnd = start;
  markComposeAnchor(live, start, contentEnd);
  if (inserted.index < doc.Paragraphs.Count && contentEnd < inserted.end) {
    doc.Range(contentEnd, inserted.end).Delete();
  }
  if (live.form === 'inline' && live.paragraphFormat) {
    try {
      var settled = paragraphAtPosition(doc, start);
      if (settled) {
        settled.paragraph.Range.ParagraphFormat =
          duplicateParagraphFormat(live.paragraphFormat);
      }
    } catch (e) { /* the host has no paragraph format to restore */ }
  }
}

function restoreComposeSelectionText(live, doc) {
  if (!live.selectionConsumed || !live.selectionText) return;
  try {
    doc.Range(live.selectionStart, live.selectionStart).InsertAfter(live.selectionText);
  } catch (e) { /* the document did not keep the text */ }
}

function removeEmptyParagraphAt(doc, position) {
  var at = paragraphAtPosition(doc, position);
  if (!at) return;
  if (at.end - at.start > 1) return;
  // Removing the empty paragraph's own mark merges the following paragraph into
  // it and keeps the empty paragraph's formatting. Removing the previous mark
  // merges the empty one back into the paragraph before it instead.
  try {
    if (at.start > 0) doc.Range(at.start - 1, at.start).Delete();
    else doc.Range(at.end - 1, at.end).Delete();
  } catch (e) { /* leave it */ }
}

// Undo an insertion that has not been recorded as complete yet: an empty paragraph
// created for a display form and the selected LaTeX text removed for the insert.
function rollbackPendingComposeInsertion(live) {
  var doc = hostApp().ActiveDocument;
  if (!doc) return;
  if (live.paragraphCreated && live.insertStart !== null) {
    removeEmptyParagraphAt(doc, live.insertStart);
  }
  restoreComposeSelectionText(live, doc);
  live.selectionConsumed = false;
  live.paragraphCreated = false;
  live.equationPara = 0;
  live.insertStart = null;
}

// Remove the equation the session inserted and restore the selected LaTeX text and
// paragraph structure from before the session.
function revertComposeInsertion(live) {
  var doc = hostApp().ActiveDocument;
  if (!doc) return;
  if (live.inserted) {
    var start = live.selectionStart;
    try {
      if (doc.Bookmarks && doc.Bookmarks.Exists(live.bookmarkName)) {
        var bookmark = doc.Bookmarks.Item(live.bookmarkName);
        start = bookmark.Range.Start;
        bookmark.Range.Delete();
        try { bookmark.Delete(); } catch (e1) { /* already gone with its range */ }
      }
    } catch (e2) { /* nothing left to remove */ }
    if (live.form !== 'inline') removeEmptyParagraphAt(doc, start);
    restoreComposeSelectionText(live, doc);
    live.inserted = false;
  } else if (live.selectionConsumed || live.paragraphCreated) {
    rollbackPendingComposeInsertion(live);
    return;
  }
  live.selectionConsumed = false;
  live.paragraphCreated = false;
  live.equationPara = 0;
  live.insertStart = null;
}

// Import one save's snippet. Numbered forms get the host field update just for the
// new number's bookmark, with a whole-document fallback.
function applyComposeLatex(live, latex, onDone) {
  if (isBlank(latex)) {
    if (live.inserted || live.selectionConsumed || live.paragraphCreated) revertComposeInsertion(live);
    onDone(null);
    return;
  }
  live.applying = true;
  fetchSnippet(live.form, latex, live, function (err, snippet) {
    if (live.aborted) { live.applying = false; onDone(null); return; }
    if (err) { live.applying = false; onDone(err); return; }
    var path = tempPath('.docx');
    try {
      writeBinaryFile(path, snippet.bytes);
    } catch (e2) {
      live.applying = false;
      onDone(new Error(t('error.write_temp_snippet', { message: (e2 && e2.message ? e2.message : e2) })));
      return;
    }
    selectComposeAnchor(live, function (err2, start) {
      if (live.aborted) {
        removeTempFile(path);
        live.applying = false;
        onDone(null);
        return;
      }
      if (err2) {
        removeTempFile(path);
        live.applying = false;
        onDone(err2);
        return;
      }
      var app = hostApp();
      var doc = app.ActiveDocument;
      var replacing = live.inserted;
      try {
        app.Selection.InsertFile(path);
        settleComposeInsertion(live, doc, start);
        live.inserted = true;
        live.lastLatex = latex;
        if (snippet.numbered) {
          try {
            app.ActiveDocument.Bookmarks.Item(live.bookmarkName).Range.Fields.Update();
          } catch (e3) {
            try { app.ActiveDocument.Fields.Update(); } catch (e4) { /* cached label */ }
          }
        }
        onDone(null);
      } catch (e5) {
        if (!replacing && !live.inserted) rollbackPendingComposeInsertion(live);
        onDone(new Error(t('error.insert_equation', { message: (e5 && e5.message ? e5.message : e5) })));
      } finally {
        removeTempFile(path);
        live.applying = false;
      }
    });
  });
}

// Poll the compose session for a save the editor published while it stays open.
function pollComposeSession(live) {
  if (live.done) return;
  bridgeGet('/session?token=' + encodeURIComponent(live.token), function (err, text) {
    if (live.done) return;
    var status = null;
    if (!err) {
      try { status = JSON.parse(text); } catch (e) { status = null; }
    }
    if (!status) {
      live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 500);
      return;
    }
    if (status.revision > live.appliedRevision && !live.applying) {
      bridgeGetBinary('/session/document?token=' + encodeURIComponent(live.token) +
        '&revision=' + status.revision, function (err2, binary) {
        if (live.done) return;
        if (err2) {
          live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 300);
          return;
        }
        live.appliedRevision = status.revision;
        applyComposeLatex(live, utf8FromBinaryString(binary), function () {
          if (!live.done) {
            live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 200);
          }
        });
      });
      return;
    }
    if (status.active) {
      live.pollTimer = setTimeout(function () { pollComposeSession(live); }, 200);
    }
  });
}

// Wait for a snippet import already in flight before touching the document.
function whenComposeIdle(live, run) {
  if (live.applying) {
    setTimeout(function () { whenComposeIdle(live, run); }, 50);
    return;
  }
  run();
}

// The editor closed: apply its last state, remove the temporary anchor, and clean up
// an insertion the user cancelled.
function finalizeCompose(live, answer) {
  if (live.applying) {
    setTimeout(function () { finalizeCompose(live, answer); }, 50);
    return;
  }
  if (answer.cancelled || isBlank(answer.latex)) {
    if (live.inserted || live.selectionConsumed || live.paragraphCreated) revertComposeInsertion(live);
    inserting = false;
    return;
  }
  if (!live.inserted || answer.latex !== live.lastLatex) {
    applyComposeLatex(live, answer.latex, function (err) {
      if (err) {
        if (live.inserted) commitComposeInsertion(live);
        inserting = false;
        alert(abandonedInsertionMessage(t('msg.insertion_failed', { message: err.message }), answer.latex));
        return;
      }
      commitComposeInsertion(live);
      inserting = false;
    });
    return;
  }
  commitComposeInsertion(live);
  inserting = false;
}

// Insert one equation object in the requested form. The editor publishes every save
// while it stays open, and each one is imported into the document, so Ctrl+S shows
// the equation without closing the editor and without saving the document.
function insertEquationObject(form) {
  if (inserting) return;
  if (activating) { alert(t('busy.insert')); return; }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc) return;
  // The object is imported into the open document, so a binary .wps/.doc cannot keep
  // it in a form the bridge reads back. An unsaved document may still be saved as .docx.
  var path = '';
  try { path = String(doc.Path || ''); } catch (e0) { path = ''; }
  var name = '';
  try { name = String(doc.FullName || ''); } catch (e1) { name = ''; }
  if (path && !/\.docx$/i.test(name)) {
    alert(t('msg.docx_only_insert'));
    return;
  }
  var token = 'compose-' + Date.now() + '-' + Math.floor(Math.random() * 1000000);
  var selection = selectionSnapshot(app);
  var para = caretParagraphIndex(app) || 0;
  if (!para && selection.hasSelection) {
    var at = paragraphAtPosition(doc, selection.start);
    if (at) para = at.index;
  }
  var paragraphFormat = form === 'inline'
    ? captureParagraphFormat(doc, para, selection.start)
    : null;
  var live = {
    token: token,
    form: form,
    fullPath: name,
    path: path ? name : '',
    para: para || 0,
    seed: selection.seed,
    selectionStart: selection.start,
    selectionEnd: selection.end,
    selectionText: selection.text,
    hasSelection: selection.hasSelection,
    deferredSelection: form === 'inline' && selection.hasSelection && selection.hasEquation,
    paragraphFormat: paragraphFormat,
    selectionConsumed: false,
    paragraphCreated: false,
    equationPara: 0,
    insertStart: null,
    bookmarkName: freshComposeBookmarkName(),
    inserted: false,
    applying: false,
    done: false,
    lastLatex: '',
    appliedRevision: 0,
    aborted: false,
    pollTimer: null
  };
  inserting = true;
  var compose = function () {
    bridgeCompose(token, live.seed, function (err, answer) {
      if (err) {
        live.done = true;
        if (live.pollTimer) { clearTimeout(live.pollTimer); live.pollTimer = null; }
        if (composeEmptyResult(err)) {
          live.aborted = true;
          whenComposeIdle(live, function () {
            if (live.inserted || live.selectionConsumed || live.paragraphCreated) revertComposeInsertion(live);
            inserting = false;
          });
          return;
        }
        if (live.inserted) commitComposeInsertion(live);
        inserting = false;
        alert(bridgeFailureMessage(err));
        return;
      }
      live.done = true;
      if (live.pollTimer) { clearTimeout(live.pollTimer); live.pollTimer = null; }
      finalizeCompose(live, answer);
    });
    pollComposeSession(live);
  };
  // /snippet reads the document for its numbering style, and the bridge only reads
  // paths it was allowed to see. Register a saved document before the first save.
  if (live.path) {
    bridgeRegister(live.path, function (registerErr) {
      if (registerErr) {
        inserting = false;
        alert(bridgeFailureMessage(registerErr));
        return;
      }
      compose();
    });
  } else {
    compose();
  }
}

// Close the document without saving so the bridge can rewrite the file, then
// turn WPS's alert setting back on for the reopen.
function closeDocumentForBridge(app, doc) {
  try {
    try { app.DisplayAlerts = 0; } catch (e) { /* not all builds expose it */ }
    doc.Saved = true;
    doc.Close(0);
    return true;
  } catch (e2) {
    return false;
  } finally {
    try { app.DisplayAlerts = 1; } catch (e3) { /* leave as is */ }
  }
}

function reopenDocument(app, fullPath) {
  try {
    app.Documents.Open(fullPath);
    return true;
  } catch (e) {
    return false;
  }
}

// The bridge is done with the file, but WPS does not have it open. Tell the user
// which file to open and why saving from WPS would damage it.
function closedDocumentMessage(fullPath) {
  return t('msg.closed_document', { path: fullPath });
}

function OnInsertInline(control) { insertEquationObject('inline'); }
function OnInsertDisplay(control) { insertEquationObject('display'); }
function OnInsertNumberedRight(control) { insertEquationObject('numbered-right'); }
function OnInsertNumberedLeft(control) { insertEquationObject('numbered-left'); }

// ---------------------------------------------------------------------------
// Numbering breaks: a hidden paragraph of reset fields, the same paragraph the
// Word add-in writes. The host cannot keep a paragraph the add-in inserted once
// the next command closes the document for the bridge, so the reset is written
// straight into the file, like every other command that edits the document.
// ---------------------------------------------------------------------------

// Insert one break paragraph after the caret's paragraph. The bridge numbers it by
// the resets already in the document and writes it hidden, so it takes no line on
// the page and never appears in print.
function insertBreak(kind) {
  if (inserting) return;
  if (activating) { alert(t('busy.insert_break')); return; }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert(withSaveRisk(t('msg.save_before_insert_break')));
    return;
  }
  if (!requireSavedDocument(doc, 'act.insert_break')) return;
  // The caret's paragraph number, as the host counts paragraphs; the bridge places the
  // break after that paragraph. Nothing is typed or saved in WPS, so WPS's writer never
  // touches the document.
  var para = caretParagraphIndex(app);
  if (!para) {
    alert(t('msg.no_caret'));
    return;
  }
  var fullPath = doc.FullName;
  inserting = true;
  if (!closeDocumentForBridge(app, doc)) {
    inserting = false;
    alert(t('error.close_failed_insert_break'));
    return;
  }
  bridgeRegister(fullPath, function (registerErr) {
    if (registerErr) {
      inserting = false;
      var reopenedAfterRegister = reopenDocument(app, fullPath);
      var registerFailure = bridgeFailureMessage(registerErr);
      if (!reopenedAfterRegister) registerFailure += '\n\n' + closedDocumentMessage(fullPath);
      alert(registerFailure);
      return;
    }
    var query = '/break?kind=' + kind + '&para=' + para +
      '&path=' + encodeURIComponent(fullPath) + '&out=' + encodeURIComponent(fullPath);
    bridgeXhr('POST', query, '',
      { contentType: 'text/plain; charset=utf-8', timeout: 60000 },
      function (err, response) {
        inserting = false;
        var reopened = reopenDocument(app, fullPath);
        if (err) {
          var failure = bridgeFailureMessage(err);
          if (!reopened) failure += '\n\n' + closedDocumentMessage(fullPath);
          alert(failure);
          return;
        }
        var index = 0;
        try { index = JSON.parse(response.responseText).index || 0; } catch (e2) { index = 0; }
        var message = t('msg.break_inserted', {
          kind: kind === 'chapter' ? t('term.next_chapter') : t('term.next_section'),
          ordinal: index ? t('msg.at_ordinal', { index: index }) : ''
        });
        if (!reopened) {
          alert(message + closedDocumentMessage(fullPath));
          return;
        }
        console.log('[MathTypeRs] ' + message);
      });
  });
}

function OnInsertChapterBreak(control) { insertBreak('chapter'); }
function OnInsertSectionBreak(control) { insertBreak('section'); }

// ---------------------------------------------------------------------------
// Input dialogs
//
// The WPS add-in page shares PluginStorage with every web dialog of the same
// add-in. A command writes its form description under a unique key, opens the
// dialog page, and waits for the page to write back the submitted values or for
// the window to close. A host without CreateWebDialog keeps using window.prompt;
// when window.prompt is missing too, the command asks for confirmation and runs
// with its default values.
// ---------------------------------------------------------------------------

var DIALOG_POLL_MS = 100;
// A dialog that stays open this long is treated as abandoned so a broken host
// cannot keep the modal window and its storage keys alive indefinitely.
var DIALOG_TIMEOUT_MS = 600000;
var dialogSequence = 0;

function wpsHost() {
  try {
    if (typeof wps !== 'undefined' && wps) return wps;
  } catch (e) { /* fall through to the window alias */ }
  return hostApp();
}

function webDialogStorage(host) {
  try {
    var storage = host.PluginStorage;
    if (storage &&
        typeof storage.getItem === 'function' &&
        typeof storage.setItem === 'function') {
      return storage;
    }
  } catch (e) { /* no storage on this host */ }
  return null;
}

// The installed add-in is served from its own directory under the versioned URL
// prefix, so the dialog page sits next to index.html.
function addinBaseUrl() {
  try {
    var location = null;
    if (typeof window !== 'undefined' && window && window.location) location = window.location;
    else if (typeof document !== 'undefined' && document && document.location) location = document.location;
    if (!location || !location.href) return '';
    var href = String(location.href).split('#')[0].split('?')[0];
    return href.replace(/[^\/]*$/, '');
  } catch (e) {
    return '';
  }
}

function forgetDialogItem(storage, key) {
  try {
    if (typeof storage.removeItem === 'function') storage.removeItem(key);
  } catch (e) { /* a stale key is harmless: every request gets its own token */ }
}

// Open a WPS web dialog for spec. onResult(values) runs with the values the
// dialog page submitted, or null when the user cancels or closes the window.
// Answers false when the host cannot open a dialog so the caller can fall back
// to window.prompt.
function openWebDialog(spec, onResult) {
  if (!spec || typeof spec !== 'object') return false;
  var host = wpsHost();
  if (!host || typeof host.CreateWebDialog !== 'function') return false;
  var storage = webDialogStorage(host);
  var base = addinBaseUrl();
  if (!storage || !/^https?:\/\//i.test(base)) return false;
  dialogSequence += 1;
  var token = String(dialogSequence) + '-' + new Date().getTime();
  var requestKey = 'mathTypeRsDialogRequest.' + token;
  var resultKey = 'mathTypeRsDialogResult.' + token;
  var payload = {
    title: spec.title || t('dialog.title'),
    fields: spec.fields || [],
    okLabel: spec.okLabel || t('dialog.ok'),
    cancelLabel: spec.cancelLabel || t('dialog.cancel')
  };
  try {
    forgetDialogItem(storage, requestKey);
    forgetDialogItem(storage, resultKey);
    storage.setItem(requestKey, JSON.stringify(payload));
  } catch (e) {
    return false;
  }
  var dialog = null;
  function cleanup() {
    forgetDialogItem(storage, requestKey);
    forgetDialogItem(storage, resultKey);
    try {
      if (dialog && typeof dialog.Delete === 'function') dialog.Delete();
    } catch (e3) { /* already closed */ }
  }
  try {
    var url = base + 'dialog.html?key=' + encodeURIComponent(token);
    var width = spec.width || 480;
    var height = spec.height || (220 + (spec.fields ? spec.fields.length : 0) * 76);
    dialog = host.CreateWebDialog(url, t('dialog.title'), width, height);
    if (!dialog) { cleanup(); return false; }
    try { dialog.IsModal = true; } catch (eModal) { /* host default is modal */ }
    dialog.Visible = true;
  } catch (eOpen) {
    cleanup();
    return false;
  }
  var finished = false;
  var timerId = null;
  var startedAt = new Date().getTime();
  function finish(values) {
    if (finished) return;
    finished = true;
    if (timerId !== null) {
      try { clearTimeout(timerId); } catch (eClear) { /* timer already fired */ }
      timerId = null;
    }
    cleanup();
    onResult(values);
  }
  function poll() {
    if (finished) return;
    if (DIALOG_TIMEOUT_MS > 0 && new Date().getTime() - startedAt >= DIALOG_TIMEOUT_MS) {
      finish(null);
      return;
    }
    var text = null;
    try { text = storage.getItem(resultKey); } catch (eRead) { text = null; }
    if (text) {
      var answer = null;
      try { answer = JSON.parse(text); } catch (eParse) { answer = null; }
      if (answer && answer.values) { finish(answer.values); return; }
      finish(null);
      return;
    }
    var visible = false;
    try { visible = dialog.Visible !== false; } catch (eVis) { visible = false; }
    if (!visible) { finish(null); return; }
    timerId = setTimeout(poll, DIALOG_POLL_MS);
  }
  poll();
  return true;
}

// Ask with window.prompt and distinguish a user cancel from a host without a
// usable prompt.
function promptText(question, fallback) {
  try {
    if (typeof window === 'undefined' || !window || typeof window.prompt !== 'function') {
      return { status: 'unavailable', value: fallback };
    }
    var answer = window.prompt(question, fallback);
    if (answer === null) return { status: 'cancel', value: null };
    if (typeof answer === 'undefined') return { status: 'unavailable', value: fallback };
    return { status: 'ok', value: answer };
  } catch (e) {
    return { status: 'unavailable', value: fallback };
  }
}

// A host with no input dialog at all still has to say what it is about to do
// before running the command with its defaults.
function confirmDialogUnavailable(detail) {
  var message = t('dialog.unavailable_default', { detail: detail });
  try {
    if (typeof wps !== 'undefined' && wps && typeof wps.confirm === 'function') {
      return wps.confirm(message);
    }
  } catch (e) { /* try the window fallback */ }
  try {
    if (typeof window !== 'undefined' && window && typeof window.confirm === 'function') {
      return window.confirm(message);
    }
  } catch (e2) { /* show the text without a choice */ }
  try { alert(message); } catch (e3) { /* nothing else to show */ }
  return true;
}

function choiceOr(value, choices, fallback) {
  var asked = String(value === null || value === undefined ? '' : value)
    .replace(/\s/g, '').toLowerCase();
  return choices.indexOf(asked) >= 0 ? asked : fallback;
}

function modifyBreakSpec() {
  return {
    title: t('dialog.modify_break.title'),
    fields: [
      {
        name: 'operation',
        label: t('dialog.modify_break.operation_label'),
        type: 'select',
        value: 'chapter',
        options: [
          { value: 'chapter', label: t('dialog.modify_break.option_chapter') },
          { value: 'section', label: t('dialog.modify_break.option_section') },
          { value: 'delete', label: t('dialog.modify_break.option_delete') }
        ]
      },
      {
        name: 'value',
        label: t('dialog.modify_break.value_label'),
        type: 'text',
        value: '1',
        pattern: '^[1-9]\\d*$',
        patternMessage: t('error.modify_break_value'),
        showWhen: { field: 'operation', values: ['chapter', 'section'] }
      }
    ]
  };
}

// An unrecognised answer must not fall back to a chapter change: the user typed
// something else, so the command stops and says what it accepts. The Chinese
// aliases are accepted in both languages, so an existing habit keeps working.
function normalizeModifyOperation(answer) {
  var asked = String(answer === null || answer === undefined ? '' : answer)
    .replace(/\s/g, '').toLowerCase();
  if (asked === 'chapter' || asked === '章号' || asked === '章') return 'chapter';
  if (asked === 'section' || asked === '节号' || asked === '节') return 'section';
  if (asked === 'delete' || asked === 'del' ||
      asked === '删除' || asked === '删除断点') return 'delete';
  return null;
}

function modifyBreakWith(app, doc, operation, value) {
  var query = operation === 'delete' ? 'delete=1' : operation + '=' + value;
  var para = caretParagraphIndex(app);
  if (!para) {
    alert(t('msg.no_caret'));
    return;
  }
  var fullPath = doc.FullName;
  inserting = true;
  if (!closeDocumentForBridge(app, doc)) {
    inserting = false;
    alert(t('error.close_failed_modify_break'));
    return;
  }
  bridgeRegister(fullPath, function (registerErr) {
    if (registerErr) {
      inserting = false;
      var reopenedAfterRegister = reopenDocument(app, fullPath);
      var registerFailure = bridgeFailureMessage(registerErr);
      if (!reopenedAfterRegister) registerFailure += '\n\n' + closedDocumentMessage(fullPath);
      alert(registerFailure);
      return;
    }
    var target = '/modify-break?para=' + para + '&' + query +
      '&path=' + encodeURIComponent(fullPath) + '&out=' + encodeURIComponent(fullPath);
    bridgeXhr('POST', target, '',
      { contentType: 'text/plain; charset=utf-8', timeout: 60000 },
      function (err, response) {
        inserting = false;
        var reopened = reopenDocument(app, fullPath);
        if (err) {
          var failure = bridgeFailureMessage(err);
          if (!reopened) failure += '\n\n' + closedDocumentMessage(fullPath);
          alert(failure);
          return;
        }
        var at = 0;
        try { at = JSON.parse(response.responseText).at || 0; } catch (e2) { at = 0; }
        var ordinal = at ? t('msg.at_ordinal', { index: at }) : '';
        var message = operation === 'delete'
          ? t('msg.break_deleted', { ordinal: ordinal })
          : t(operation === 'chapter' ? 'msg.break_changed_chapter' : 'msg.break_changed_section',
              { value: value, ordinal: ordinal });
        if (!reopened) {
          alert(message + '\n' + closedDocumentMessage(fullPath));
          return;
        }
        console.log('[MathTypeRs] ' + message);
      });
  });
}

// Rewrite or delete the nearest chapter/section break before the caret. Like the
// insert commands, the bridge edits the file on disk, so the document is closed
// for the write and reopened afterwards.
function modifyBreak() {
  if (inserting) return;
  if (activating) { alert(t('busy.modify_break')); return; }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert(withSaveRisk(t('msg.save_before_modify_break')));
    return;
  }
  if (!requireSavedDocument(doc, 'act.modify_break')) return;
  if (openWebDialog(modifyBreakSpec(), function (values) {
        if (!values) return;
        var operation = normalizeModifyOperation(values.operation);
        var value = String(values.value === undefined ? '' : values.value).replace(/\s/g, '');
        if (!operation) {
          alert(t('dialog.modify_break.invalid'));
          return;
        }
        if (operation !== 'delete' && !/^[1-9]\d*$/.test(value)) {
          alert(t('error.modify_break_value'));
          return;
        }
        modifyBreakWith(app, doc, operation, value);
      })) return;
  var opAnswer = promptText(t('dialog.modify_break.operation'), 'chapter');
  if (opAnswer.status === 'cancel') return;
  if (opAnswer.status === 'unavailable') {
    if (!confirmDialogUnavailable(t('dialog.fallback.modify_break'))) return;
    modifyBreakWith(app, doc, 'chapter', '1');
    return;
  }
  var operation = normalizeModifyOperation(opAnswer.value);
  if (!operation) {
    alert(t('dialog.modify_break.invalid'));
    return;
  }
  var value = '';
  if (operation !== 'delete') {
    var valueAnswer = promptText(
      operation === 'chapter' ? t('dialog.modify_break.chapter_value') : t('dialog.modify_break.section_value'),
      '1'
    );
    if (valueAnswer.status === 'cancel') return;
    if (valueAnswer.status === 'unavailable') {
      var detail = operation === 'chapter'
        ? t('dialog.fallback.modify_chapter')
        : t('dialog.fallback.modify_section');
      if (!confirmDialogUnavailable(detail)) return;
      value = '1';
    } else {
      value = String(valueAnswer.value || '').replace(/\s/g, '');
      if (!/^[1-9]\d*$/.test(value)) {
        alert(t('error.modify_break_value'));
        return;
      }
    }
  }
  modifyBreakWith(app, doc, operation, value);
}

function OnModifyBreak(control) { modifyBreak(); }

// The comma or enumeration separator between object indices in the report.
function formatDocumentIndices(indices) {
  var parts = [];
  for (var i = 0; i < indices.length; i++) parts.push(String(indices[i]));
  return parts.join(addinLanguage() === 'zh-CN' ? '、' : ', ');
}

// Turn the bridge's /document-health JSON into the report lines shown under the
// service health result.
function describeDocumentHealth(answer, doc) {
  var equations = answer && typeof answer.equations === 'number' ? answer.equations : 0;
  var lines = [];
  if (equations === 0) {
    lines.push(t('msg.health_document_none'));
  } else if (answer.ok) {
    lines.push(t('msg.health_document_ok', { equations: equations }));
  } else {
    lines.push(t('msg.health_document_issues', { equations: equations }));
    if (answer.missing_embeddings && answer.missing_embeddings.length) {
      lines.push(t('msg.health_missing_embeddings', {
        indices: formatDocumentIndices(answer.missing_embeddings)
      }));
    }
    if (answer.wps_wrapped && answer.wps_wrapped.length) {
      lines.push(t('msg.health_wps_wrapped', {
        indices: formatDocumentIndices(answer.wps_wrapped)
      }));
    }
    if (answer.literal_scripts && answer.literal_scripts.length) {
      lines.push(t('msg.health_literal_scripts', {
        indices: formatDocumentIndices(answer.literal_scripts)
      }));
    }
  }
  var unsaved = false;
  try { unsaved = doc.Saved === false; } catch (e) { unsaved = false; }
  if (unsaved) lines.push(t('msg.health_disk_version'));
  return lines.join('\n');
}

// Check the saved .docx behind the open document. The disk copy is the only one
// the bridge can inspect; a failed check appends a line and keeps the service
// health verdict intact.
function appendDocumentHealth(message, app, doc, onDone) {
  var fullPath = '';
  var name = '';
  try { fullPath = String(doc.FullName || ''); } catch (e) { fullPath = ''; }
  try { name = String(doc.Name || fullPath); } catch (e2) { name = fullPath; }
  if (!fullPath || !/\.docx$/i.test(name)) { onDone(message); return; }
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e3) {
    onDone(message + '\n' + t('msg.health_check_failed', {
      message: (e3 && e3.message ? e3.message : e3)
    }));
    return;
  }
  bridgePostDocument('/document-health', data, false, function (err, reply) {
    if (err) {
      onDone(message + '\n' + t('msg.health_check_failed', {
        message: bridgeFailureMessage(err)
      }));
      return;
    }
    var answer;
    try {
      answer = JSON.parse(reply);
    } catch (e4) {
      onDone(message + '\n' + t('msg.health_check_failed', {
        message: (e4 && e4.message ? e4.message : e4)
      }));
      return;
    }
    onDone(message + '\n' + describeDocumentHealth(answer, doc));
  });
}

function OnCheckBridge(control) {
  bridgeGet('/health', function (err, body) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    var message = t('msg.health_ok', { base: BRIDGE_BASE, body: body, version: addinVersion() });
    var app = hostApp();
    var doc = null;
    try { doc = app.ActiveDocument; } catch (e) { doc = null; }
    if (!doc) { alert(message); return; }
    appendDocumentHealth(message, app, doc, function (finalMessage) { alert(finalMessage); });
  });
}

function normalizeCrossrefTarget(answer) {
  var asked = String(answer === null || answer === undefined ? '' : answer).replace(/\s/g, '');
  if (/^\d+$/.test(asked) || asked.toLowerCase() === 'latest') return asked;
  return null;
}

function crossReferenceWith(app, doc, target) {
  var para = caretParagraphIndex(app);
  if (!para) {
    alert(t('msg.no_caret'));
    return;
  }
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e0b) {
    alert(t('error.read_document', { message: (e0b && e0b.message ? e0b.message : e0b) }));
    return;
  }
  var fullPath = doc.FullName;
  inserting = true;
  if (!closeDocumentForBridge(app, doc)) {
    inserting = false;
    alert(t('error.close_failed_crossref'));
    return;
  }
  bridgeXhr('POST', '/crossref?to=' + encodeURIComponent(target) + '&at=' + para,
    binaryStringToBytes(data),
    { contentType: 'application/octet-stream', timeout: 60000 },
    function (err, response) {
      inserting = false;
      if (err) {
        var failure = bridgeFailureMessage(err);
        if (err.status === 400 && /numbered equation/.test(err.body || '')) {
          failure = t('error.no_numbered_equation') + '\n\n' + failure;
        }
        var reopened = reopenDocument(app, fullPath);
        if (!reopened) failure += '\n\n' + closedDocumentMessage(fullPath);
        alert(failure);
        return;
      }
      var answer;
      try {
        answer = JSON.parse(response.responseText);
      } catch (e2) {
        var reopenedParse = reopenDocument(app, fullPath);
        alert(t('error.crossref_unparseable', { message: (e2 && e2.message ? e2.message : e2) }) +
          (reopenedParse ? '' : '\n\n' + closedDocumentMessage(fullPath)));
        return;
      }
      if (typeof answer.docx !== 'string') {
        var reopenedShape = reopenDocument(app, fullPath);
        alert(t('error.crossref_unexpected') +
          (reopenedShape ? '' : '\n\n' + closedDocumentMessage(fullPath)));
        return;
      }
      try {
        writeBinaryFile(fullPath, base64ToBinary(answer.docx));
      } catch (e3) {
        var reopenedWrite = reopenDocument(app, fullPath);
        var writeFailure = t('error.write_back_document', { message: (e3 && e3.message ? e3.message : e3) });
        if (!reopenedWrite) writeFailure += '\n\n' + closedDocumentMessage(fullPath);
        alert(writeFailure);
        return;
      }
      var reopenedAfterWrite = reopenDocument(app, fullPath);
      var bookmark = answer.bookmark || '';
      var message = t('msg.crossref_inserted', { name: bookmark ? t('msg.name_paren', { name: bookmark }) : '' });
      if (!reopenedAfterWrite) {
        alert(message + closedDocumentMessage(fullPath));
        return;
      }
      console.log('[MathTypeRs] ' + message);
    });
}

// Ribbon entry: put a REF field to a numbered equation at the caret's paragraph.
// The reference is written into the file, so the document is closed for the
// bridge write and reopened afterwards, like the chapter and section resets.
function OnCrossReference(control) {
  if (inserting) return;
  if (activating) {
    alert(t('busy.cross_reference'));
    return;
  }
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert(withSaveRisk(t('msg.save_before_crossref')));
    return;
  }
  if (!requireSavedDocument(doc, 'act.insert_crossref')) return;
  var spec = {
    title: t('dialog.crossref.title'),
    fields: [
      {
        name: 'target',
        label: t('dialog.crossref.target'),
        type: 'text',
        value: 'latest',
        pattern: '^(?:\\d+|latest)$',
        ignoreCase: true,
        patternMessage: t('error.crossref_target')
      }
    ]
  };
  if (openWebDialog(spec, function (values) {
        if (!values) return;
        var target = normalizeCrossrefTarget(values.target);
        if (target === null) { alert(t('error.crossref_target')); return; }
        crossReferenceWith(app, doc, target);
      })) return;
  var target = 'latest';
  var answer = promptText(t('dialog.crossref.target'), 'latest');
  if (answer.status === 'cancel') return;
  if (answer.status === 'unavailable') {
    if (!confirmDialogUnavailable(t('dialog.fallback.crossref'))) return;
  } else {
    var asked = normalizeCrossrefTarget(answer.value);
    if (asked !== null) target = asked;
  }
  crossReferenceWith(app, doc, target);
}


// ---------------------------------------------------------------------------
// Object activation ("double-click to edit") — WPS on Linux has no OLE host, so
// the add-in asks the bridge to hand the object's equation to the desktop
// editor and gives back the updated document. Selected object + button always
// works; a real double-click works wherever WPS exposes the event.
// ---------------------------------------------------------------------------

// One editing round trip is in flight; further triggers are ignored.
var activating = false;

// How often a running edit session asks the bridge whether the editor saved.
var SESSION_POLL_MS = 400;

// Equations the bridge can edit: our own objects and MathType's (`Equation.DSMT4`).
function isOurEquationShape(shape) {
  try {
    var progId = shape.OLEFormat.ProgID;
    return !!progId && (progId.indexOf('MathTypeRs') === 0 || progId === 'Equation.DSMT4');
  } catch (e) {
    return false;
  }
}

// The 1-based ordinal of the MathTypeRs object under the selection, counting
// only such objects, or 0 when none is selected.
function selectedEquationOrdinal(app) {
  var doc = app.ActiveDocument;
  if (!doc || !doc.InlineShapes) return 0;
  var sel = null;
  try {
    if (app.Selection && app.Selection.InlineShapes && app.Selection.InlineShapes.Count > 0) {
      sel = app.Selection.InlineShapes.Item(1);
    }
  } catch (e) { sel = null; }
  var ordinal = 0;
  var start = null;
  try { start = sel ? sel.Range.Start : null; } catch (e2) { start = null; }
  var count = doc.InlineShapes.Count;
  for (var i = 1; i <= count; i++) {
    var shape;
    try { shape = doc.InlineShapes.Item(i); } catch (e3) { continue; }
    if (!isOurEquationShape(shape)) continue;
    ordinal++;
    if (start !== null) {
      var shapeStart = null;
      try { shapeStart = shape.Range.Start; } catch (e4) { shapeStart = null; }
      if (shapeStart !== null && shapeStart === start) return ordinal;
    }
  }
  // Nothing (or nothing recognisable) selected: the only object still works.
  return ordinal === 1 ? 1 : 0;
}

// The 1-based ordinals of the equation objects the selection range covers,
// counting only the objects the bridge's default ProgID filter counts. Unlike
// selectedEquationOrdinal this reports every object the range touches, and a
// collapsed caret at an object edge does not count.
function selectedEquationOrdinals(app) {
  var none = { ordinals: [], count: 0 };
  var doc = app.ActiveDocument;
  if (!doc || !doc.InlineShapes) return none;
  var start = null;
  var end = null;
  try {
    start = app.Selection.Range.Start;
    end = app.Selection.Range.End;
  } catch (e) { return none; }
  if (typeof start !== 'number' || typeof end !== 'number') return none;
  var ordinals = [];
  var count = 0;
  var ordinal = 0;
  for (var i = 1; i <= doc.InlineShapes.Count; i++) {
    var shape;
    try { shape = doc.InlineShapes.Item(i); } catch (e2) { continue; }
    if (!isOurEquationShape(shape)) continue;
    ordinal++;
    count++;
    var shapeStart = null;
    var shapeEnd = null;
    try {
      shapeStart = shape.Range.Start;
      shapeEnd = shape.Range.End;
    } catch (e3) { continue; }
    if (typeof shapeStart !== 'number' || typeof shapeEnd !== 'number') continue;
    if (shapeStart < end && shapeEnd > start) ordinals.push(ordinal);
  }
  return { ordinals: ordinals, count: count };
}

// Select the index-th equation object among the editable ones, so the document shows
// which object the editor is working on. Returns false when the host cannot select.
function selectEquationObject(app, index) {
  var doc = app.ActiveDocument;
  if (!doc || !doc.InlineShapes) return false;
  var ordinal = 0;
  for (var i = 1; i <= doc.InlineShapes.Count; i++) {
    var shape;
    try { shape = doc.InlineShapes.Item(i); } catch (e) { continue; }
    if (!isOurEquationShape(shape)) continue;
    ordinal++;
    if (ordinal !== index) continue;
    try { shape.Range.Select(); return true; } catch (e2) { /* older host */ }
    try { shape.Select(); return true; } catch (e3) { /* no selection API */ }
    return false;
  }
  return false;
}

// Mark the object being edited. Selecting it is the marker; a status-bar hint stands
// in when the host cannot select an inline shape.
function markEquationEdit(app, index) {
  if (selectEquationObject(app, index)) return;
  try { app.StatusBar = t('msg.editing_equation', { index: index }); } catch (e) { /* not exposed */ }
}

function clearEquationMark(app) {
  try { app.StatusBar = ''; } catch (e) { /* not exposed */ }
}

// The document stayed open during the session, so the user may have typed into it,
// saved it, or both. Ask before a write-back replaces those edits.
function confirmReplacingEdits() {
  var commit = false;
  try {
    commit = wps.confirm(t('confirm.replace_edits'));
  } catch (e) { commit = true; }
  return commit;
}

// Whether the document holds edits this session did not make: saved ones show up as
// different bytes on disk, unsaved ones as the dirty flag. Pre-existing unsaved state
// was confirmed before the session started and compatibility mode keeps the flag set
// after a reopen, so only a dirty flag that appeared during the session is new evidence.
function documentChangedSince(session, current) {
  var onDisk = null;
  try { onDisk = hostApp().FileSystem.readAsBinaryString(session.fullPath); } catch (e) { onDisk = null; }
  if (onDisk !== session.baseline) return true;
  var unsavedNow = false;
  try { unsavedNow = current.Saved === false; } catch (e2) { unsavedNow = false; }
  return unsavedNow && !session.dirtyAtStart;
}

function sameDocumentAsSession(app, session) {
  var current = null;
  try { current = app.ActiveDocument; } catch (e) { current = null; }
  var samePath = false;
  try { samePath = !!current && sameDocumentPath(current.FullName, session.fullPath); } catch (e2) { samePath = false; }
  return samePath ? current : null;
}

// Hand the object's equation to the editor through the bridge. WPS holds the open
// file locked on Windows, so the bridge edits a copy in the temp directory and the
// document stays open for the whole session. Each save made in the editor is written
// back while the session runs, and only that write-back closes the document; it is
// reopened at once and the edited object is selected again, like the insert path.
function activateEquationObject(app, index) {
  if (activating) return;
  if (inserting) { alert(t('busy.insert_running_edit')); return; }
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert(withSaveRisk(t('msg.save_before_edit_equation')));
    return;
  }
  // Never call doc.Save() here: WPS's own writer re-serialises the whole document
  // (and that is what scrambles MathType documents). Unsaved text cannot survive the
  // first write-back, so it is confirmed once here. The insert path instead requires
  // a save before it starts. Compatibility mode reports an unmodified document as
  // unsaved too, so this prompt can appear there as well. Later write-backs only ask
  // about edits made during the session.
  var unsaved = false;
  try { unsaved = doc.Saved === false; } catch (e0) { unsaved = false; }
  if (unsaved) {
    var go = false;
    try {
      go = wps.confirm(withSaveRisk(t('confirm.unsaved_edit_start')));
    } catch (e1) { go = true; }
    if (!go) return;
  }
  // The bridge edits a copy of the file on disk; every write-back asks before dropping
  // anything WPS gained after this point.
  var copyPath = bridgeStagingPath('.docx');
  var session = {
    token: 'mathtype-rs-' + new Date().getTime(),
    copyPath: copyPath,
    fullPath: doc.FullName,
    index: index,
    // The document's bytes as of the last write this session made: the baseline for
    // telling this session's own writes from edits made in WPS while it ran.
    baseline: null,
    // Highest save revision the poll has written back.
    written: 0,
    // Highest save revision seen, written back once the current write finishes.
    pending: 0,
    busy: false,
    // Set when a write-back must not happen again: the user kept their edits, the
    // document was switched, or the document could not take the write. The copy stays.
    stopped: false,
    active: true,
    timer: null,
    pollMisses: 0,
    // Whether WPS already marked the document unsaved when the session started. That
    // state was confirmed before the copy was made.
    dirtyAtStart: unsaved
  };
  try {
    session.baseline = hostApp().FileSystem.readAsBinaryString(session.fullPath);
    writeBinaryFile(copyPath, session.baseline);
  } catch (e2) {
    alert(t('error.copy_create_failed', { path: copyPath }));
    return;
  }
  activating = true;
  markEquationEdit(app, index);
  bridgeRegister(copyPath, function (registerErr) {
    if (registerErr) {
      session.active = false;
      activating = false;
      clearEquationMark(app);
      alert(t('error.edit_not_started', { message: bridgeFailureMessage(registerErr), path: copyPath }));
      return;
    }
    var query = '/activate?index=' + index +
      '&path=' + encodeURIComponent(copyPath) +
      '&out=' + encodeURIComponent(copyPath) +
      '&token=' + encodeURIComponent(session.token);
    bridgeXhr('POST', query, '',
      // The request lives as long as the editing session.
      { contentType: 'text/plain; charset=utf-8', timeout: 3600000 },
      function (err, response) {
        session.active = false;
        stopSessionPolling(session);
        finishActivation(app, session, err, response);
      });
    pollSession(session);
  });
}

// Ask the bridge whether the editor saved. A save reaches the document as soon as
// the poll sees it, without waiting for the session to end.
function pollSession(session) {
  if (!session.active) return;
  session.timer = setTimeout(function () {
    if (!session.active) return;
    bridgeGet('/session?token=' + encodeURIComponent(session.token), function (err, text) {
      if (!session.active) return;
      if (err) {
        // A bridge that went away fails the /activate request too; stop asking.
        if (err.unreachable) return;
        // The first poll can overtake the request that registers the session, and a
        // bridge that does not publish sessions answers 404 forever. Give the former
        // a few seconds, then stop for good.
        var retries = err.status === 404 ? 25 : (err.status >= 500 ? 5 : 0);
        if (session.pollMisses < retries) {
          session.pollMisses += 1;
          pollSession(session);
        }
        return;
      }
      session.pollMisses = 0;
      var state = null;
      try { state = JSON.parse(text); } catch (e) { state = null; }
      if (state && state.revision > session.written) requestWriteBack(session, state.revision);
      pollSession(session);
    });
  }, SESSION_POLL_MS);
}

function stopSessionPolling(session) {
  if (session.timer) {
    clearTimeout(session.timer);
    session.timer = null;
  }
}

function requestWriteBack(session, revision) {
  if (revision > session.pending) session.pending = revision;
  pumpWriteBack(session);
}

// One write-back at a time: a save seen while the document is closed waits its turn.
function pumpWriteBack(session) {
  if (session.busy || session.stopped || session.pending <= session.written) return;
  session.busy = true;
  var revision = session.pending;
  bridgeGetBinary('/session/document?token=' + encodeURIComponent(session.token) +
    '&revision=' + revision, function (err, data) {
    if (err) {
      session.busy = false;
      // 409: a newer save replaced this one; the next poll brings its number.
      // Any other failure drops this fetch: the bridge writes the session's last
      // document to the copy at the end, so the final write-back still has it.
      if (err.status !== 409) session.pending = session.written;
      return;
    }
    writeBackDuringSession(session, data, function (written) {
      if (written) session.written = revision;
      session.busy = false;
      pumpWriteBack(session);
    });
  });
}

// Put one save into the open document. Only this closes the document: WPS keeps the
// file locked while it is open, so the bytes are written with the document closed and
// the document is reopened and the edited object selected again at once.
function writeBackDuringSession(session, data, done) {
  var app = hostApp();
  var current = sameDocumentAsSession(app, session);
  if (!current) {
    session.stopped = true;
    alert(t('error.switched_write_back', { path: session.copyPath }));
    done(false);
    return;
  }
  if (documentChangedSince(session, current) && !confirmReplacingEdits()) {
    session.stopped = true;
    alert(t('error.write_back_kept_open', { path: session.copyPath }));
    done(false);
    return;
  }
  if (!closeDocumentForBridge(app, current)) {
    session.stopped = true;
    alert(t('error.close_failed_write_back', { path: session.copyPath }));
    done(false);
    return;
  }
  try {
    writeBinaryFile(session.fullPath, data);
  } catch (e) {
    var failure = t('error.write_back_failed', { path: session.fullPath, copy: session.copyPath });
    if (!reopenDocument(app, session.fullPath)) failure += '\n\n' + closedDocumentMessage(session.fullPath);
    session.stopped = true;
    alert(failure);
    done(false);
    return;
  }
  session.baseline = data;
  if (!reopenDocument(app, session.fullPath)) {
    session.stopped = true;
    alert(t('msg.equation_updated') + closedDocumentMessage(session.fullPath) +
      t('msg.writes_go_to_copy', { copy: session.copyPath }));
    done(true);
    return;
  }
  selectEquationObject(app, session.index);
  done(true);
}

// Wait for a write-back in flight, then settle the session.
function finishActivation(app, session, err, response) {
  if (session.busy) {
    setTimeout(function () { finishActivation(app, session, err, response); }, 50);
    return;
  }
  settleActivation(app, session, err, response);
}

function settleActivation(app, session, err, response) {
  var copyPath = session.copyPath;
  if (err) {
    // The editor may have saved after the last poll, and the bridge keeps a failed
    // session readable. Fetch its last revision and write that back before deciding
    // what to do with the copy.
    bridgeGet('/session?token=' + encodeURIComponent(session.token), function (statusErr, text) {
      var revision = null;
      if (!statusErr && text) {
        try {
          var state = JSON.parse(text);
          if (state && typeof state.revision === 'number') revision = state.revision;
        } catch (e) { revision = null; }
      }
      function finish(settled) {
        activating = false;
        clearEquationMark(app);
        if (!settled) {
          alert(t('msg.failure_copy_kept', { message: bridgeFailureMessage(err), path: copyPath }));
          return;
        }
        removeTempFile(copyPath);
        alert(bridgeFailureMessage(err));
      }
      if (revision === null) {
        // Nothing says what the bridge published. A stopped session already named the
        // copy as its recovery path, so only a session that never stopped may drop it.
        finish(!session.stopped);
        return;
      }
      flushSavedRevision(session, revision, finish);
    });
    return;
  }
  var answer = null;
  try { answer = JSON.parse(response.responseText); } catch (e) { answer = null; }
  // A bridge that does not report revisions writes every save back only at the end.
  var revisioned = !!(answer && typeof answer.revision === 'number');
  var revision = revisioned ? answer.revision : 0;
  if (answer && answer.cancelled) {
    // The window closed without saving anything after the last Ctrl+S, but that
    // explicit save is what the user asked to keep. Stay busy until it is written.
    flushSavedRevision(session, revisioned ? revision : 0, function (settled) {
      activating = false;
      if (settled) removeTempFile(copyPath);
      clearEquationMark(app);
    });
    return;
  }
  activating = false;
  if (session.stopped) {
    // The user kept their edits, or the document could not take the write. Any save
    // the poll did not write is in the copy, which the alerts already named.
    if (revisioned && revision > session.written) {
      alert(t('msg.pending_saves_at_end', { path: copyPath }));
    }
    clearEquationMark(app);
    return;
  }
  if (revisioned && revision <= session.written) {
    // Every save, including the last one, already reached the document.
    removeTempFile(copyPath);
    clearEquationMark(app);
    return;
  }
  // The last save was made as the session ended and the poll did not fetch it: the
  // bridge wrote the finished document to the copy, so it is written back as before.
  var current = sameDocumentAsSession(app, session);
  if (!current) {
    alert(t('error.switched_write_back', { path: copyPath }));
    clearEquationMark(app);
    return;
  }
  if (documentChangedSince(session, current) && !confirmReplacingEdits()) {
    alert(t('error.write_back_kept_open', { path: copyPath }));
    clearEquationMark(app);
    return;
  }
  var edited;
  try {
    edited = hostApp().FileSystem.readAsBinaryString(copyPath);
  } catch (e8) {
    alert(t('error.read_edited_copy', { path: copyPath }));
    clearEquationMark(app);
    return;
  }
  if (!closeDocumentForBridge(app, current)) {
    alert(t('error.close_failed_write_back', { path: copyPath }));
    clearEquationMark(app);
    return;
  }
  try {
    writeBinaryFile(session.fullPath, edited);
  } catch (e9) {
    var failure = t('error.write_back_failed', { path: session.fullPath, copy: copyPath });
    if (!reopenDocument(app, session.fullPath)) failure += '\n\n' + closedDocumentMessage(session.fullPath);
    alert(failure);
    clearEquationMark(app);
    return;
  }
  removeTempFile(copyPath);
  if (reopenDocument(app, session.fullPath)) {
    selectEquationObject(app, session.index);
  } else {
    alert(t('msg.equation_updated') + closedDocumentMessage(session.fullPath));
  }
  clearEquationMark(app);
}

// Write the newest save the poll did not fetch before the session ended. `done` is told
// whether the copy can be removed: only a session that wrote everything may drop it.
function flushSavedRevision(session, revision, done) {
  if (session.stopped) {
    done(false);
    return;
  }
  if (revision <= session.written || revision === 0) {
    done(true);
    return;
  }
  bridgeGetBinary('/session/document?token=' + encodeURIComponent(session.token) +
    '&revision=' + revision, function (err, data) {
    if (err) {
      alert(t('error.last_save_not_written',
        { path: session.copyPath, message: bridgeFailureMessage(err) }));
      done(false);
      return;
    }
    writeBackDuringSession(session, data, function (written) { done(written); });
  });
}

// Ribbon entry: copy the selected equation object to the system clipboard in
// all four formats (the bridge reads the object and writes the clipboard).
function OnCopyEquation(control) {
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path) {
    alert(withSaveRisk(t('msg.save_before_copy_equation')));
    return;
  }
  var index = selectedEquationOrdinal(app);
  if (index === 0) {
    alert(t('msg.select_object_copy'));
    return;
  }
  var fullPath = doc.FullName;
  bridgeRegister(fullPath, function (registerErr) {
    if (registerErr) { alert(bridgeFailureMessage(registerErr)); return; }
    bridgeXhr('POST',
      '/clipboard/write?path=' + encodeURIComponent(fullPath) + '&index=' + index, '',
      { contentType: 'text/plain; charset=utf-8', timeout: 30000 },
      function (err, response) {
        if (err) { alert(bridgeFailureMessage(err)); return; }
        try {
          var answer = JSON.parse(response.responseText);
          console.log('[MathTypeRs] 已复制：' + answer.latex);
        } catch (e) { /* the receipt is informational */ }
      });
  });
}

// Ribbon entry: edit the selected equation object.
function OnEditEquation(control) {
  var app = hostApp();
  var index = selectedEquationOrdinal(app);
  if (index === 0) {
    alert(t('msg.select_object_edit'));
    return;
  }
  activateEquationObject(app, index);
}

// ---------------------------------------------------------------------------
// Conversion and document commands: they read the selection or the whole file,
// hand it to the bridge, and put the answer back. Every one of them reports the
// bridge's reason instead of failing silently.
// ---------------------------------------------------------------------------

// A bridge failure keeps its own message (unreachable or HTTP status); an error
// raised before the request is shown as it is.
function bridgeOrLocalMessage(error) {
  if (error && (error.unreachable || typeof error.status === 'number')) {
    return bridgeFailureMessage(error);
  }
  return error && error.message ? error.message : String(error);
}

// The open document's location, read defensively: WPS can throw "No directory"
// from path and name properties of a compatibility mode document. The error is
// kept so commands can report it instead of failing silently. A Saved property
// that cannot be read counts as unsaved, with its error kept for the prompt.
function documentLocation(doc) {
  var location = {
    fullName: '',
    path: '',
    name: '',
    saved: true,
    savedError: null,
    error: null
  };
  try {
    location.fullName = String(doc.FullName || '');
    location.path = String(doc.Path || '');
    location.name = String(doc.Name || '');
  } catch (e) {
    location.error = e && e.message ? e.message : String(e);
  }
  try {
    location.saved = doc.Saved !== false;
  } catch (e2) {
    location.saved = false;
    location.savedError = e2 && e2.message ? e2.message : String(e2);
  }
  return location;
}

// <document directory>/<document stem><suffix>, with the host's own separator.
// The directory and file name come from the caller, already read and checked.
function documentOutputPath(dir, name, suffix) {
  var sep = dir.indexOf('\\') >= 0 ? '\\' : '/';
  return dir + sep + stripExtension(name) + suffix;
}

// The ordinal of the equation object the user has selected, or 0 when the
// selection is not an equation object. Unlike selectedEquationOrdinal there is
// no "only one object in the document" fallback: conversion commands act on the
// selection, not on an arbitrary object.
function selectedEquationForConversion(app) {
  var shape = null;
  try {
    if (app.Selection.InlineShapes && app.Selection.InlineShapes.Count > 0) {
      shape = app.Selection.InlineShapes.Item(1);
    }
  } catch (e) { shape = null; }
  if (!shape || !isOurEquationShape(shape)) return 0;
  return selectedEquationOrdinal(app);
}

// The LaTeX behind the selection: the selected equation object's stream when one
// is selected, the selected text otherwise. onDone(err, latex).
function selectionLatexSource(app, onDone) {
  var index = selectedEquationForConversion(app);
  if (index === 0) {
    onDone(null, selectionLatex());
    return;
  }
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName) {
    onDone(new Error(withSaveRisk(t('msg.save_before_convert'))), null);
    return;
  }
  if (!confirmDiskVersion(doc, 'act.convert')) {
    onDone({ cancelled: true }, null);
    return;
  }
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    onDone(new Error(t('error.read_document', { message: (e && e.message ? e.message : e) })), null);
    return;
  }
  bridgePostDocument('/equation?index=' + index, data, false, function (err, text) {
    if (err) { onDone(err, null); return; }
    try {
      var answer = JSON.parse(text);
      onDone(null, answer.latex || '');
    } catch (e) {
      onDone(new Error(t('error.convert_unparseable', { message: (e && e.message ? e.message : e) })), null);
    }
  });
}

// A ribbon command that reads the document must not run while an insert or an
// editing session owns it: the file on disk is then mid-change or unlocked only
// for the bridge. Silent for an insert in flight, explained for an editor session.
// `messageKey` names the busy.* entry of the command being refused.
function busyWithDocument(messageKey) {
  if (inserting) return true;
  if (activating) {
    alert(t(messageKey));
    return true;
  }
  return false;
}

// Ribbon entry: replace the selection with the LaTeX of the selected equation.
// The selection's LaTeX, normalised by the bridge, replaces the selection: an
// equation object becomes its LaTeX source. `done` runs afterwards.
function equationToLatex(app, done) {
  // Keep the selection's Range: the bridge round trips take time, and the user
  // may move the caret before the answer arrives.
  var target = null;
  try { target = app.Selection.Range; } catch (e) { target = null; }
  selectionLatexSource(app, function (err, latex) {
    if (err) { if (!err.cancelled) alert(bridgeOrLocalMessage(err)); done(false); return; }
    if (isBlank(latex)) {
      alert(t('msg.select_equation_or_latex', { command: t('cmd.equation_to_latex') }));
      done(false);
      return;
    }
    bridgePostText('from=latex&to=latex', latex, function (err2, canonical) {
      if (err2) { alert(bridgeFailureMessage(err2)); done(false); return; }
      try {
        if (target && typeof target.Text === 'string') target.Text = canonical;
        else app.Selection.Text = canonical;
        done(true);
      } catch (e) {
        alert(t('error.replace_text_failed', { message: (e && e.message ? e.message : e) }));
        done(false);
      }
    });
  });
}

function OnEquationToLatex(control) {
  if (busyWithDocument('busy.convert')) return;
  equationToLatex(hostApp(), function () {});
}

// The selected LaTeX text becomes an Office native equation. The bridge answers
// a one-paragraph docx holding inline Office Math, which the host imports over
// the selection through the same paragraph merge and format restore as the
// inline insert, without touching the system clipboard. A selection that
// already holds an equation is refused, as on the Word side.
function latexToEquation(app, done) {
  if (selectedEquationForConversion(app) !== 0) {
    alert(t('msg.selection_is_equation'));
    done(false);
    return;
  }
  var latex = selectionLatex();
  if (isBlank(latex)) {
    alert(t('msg.select_latex_only', { command: t('cmd.latex_to_equation') }));
    done(false);
    return;
  }
  var doc = app.ActiveDocument;
  if (!doc) {
    done(false);
    return;
  }
  var selection = selectionSnapshot(app);
  var para = caretParagraphIndex(app) || 0;
  if (!para && selection.hasSelection) {
    var at = paragraphAtPosition(doc, selection.start);
    if (at) para = at.index;
  }
  var fullName = '';
  try { fullName = String(doc.FullName || ''); } catch (e) { fullName = ''; }
  var live = {
    form: 'inline',
    native: true,
    fullPath: fullName,
    path: '',
    para: para,
    seed: selection.seed,
    selectionStart: selection.start,
    selectionEnd: selection.end,
    selectionText: selection.text,
    hasSelection: selection.hasSelection,
    deferredSelection: false,
    paragraphFormat: captureParagraphFormat(doc, para, selection.start),
    selectionConsumed: false,
    paragraphCreated: false,
    equationPara: 0,
    insertStart: null,
    bookmarkName: freshComposeBookmarkName(),
    inserted: false,
    applying: false,
    done: false,
    lastLatex: '',
    appliedRevision: 0,
    aborted: false,
    pollTimer: null
  };
  applyComposeLatex(live, latex, function (err) {
    if (err) {
      alert(bridgeOrLocalMessage(err));
      done(false);
      return;
    }
    commitComposeInsertion(live);
    done(true);
  });
}

function OnLatexToEquation(control) {
  if (busyWithDocument('busy.convert')) return;
  latexToEquation(hostApp(), function () {});
}

// Ribbon entry: TeX toggle. An equation becomes LaTeX, LaTeX becomes an
// equation; anything else is reported.
function OnToggleTex(control) {
  if (busyWithDocument('busy.toggle')) return;
  var app = hostApp();
  if (selectedEquationForConversion(app) !== 0) {
    equationToLatex(app, function () {});
    return;
  }
  if (isBlank(selectionLatex())) {
    alert(t('msg.select_equation_or_latex', { command: t('cmd.toggle_tex') }));
    return;
  }
  latexToEquation(app, function () {});
}

// Ribbon entry: render the selected equation and save the PNG next to the document.
function OnExportPng(control) {
  if (busyWithDocument('busy.export_png')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.Path || !doc.Name) {
    alert(withSaveRisk(t('msg.save_before_export_png')));
    return;
  }
  selectionLatexSource(app, function (err, latex) {
    if (err) { if (!err.cancelled) alert(bridgeOrLocalMessage(err)); return; }
    if (isBlank(latex)) {
      alert(t('msg.select_equation_or_latex', { command: t('cmd.export_png') }));
      return;
    }
    var outPath = documentOutputPath(doc.Path, doc.Name, '.png');
    bridgePostBinary('from=latex&to=png', latex, function (err2, data) {
      if (err2) { alert(bridgeFailureMessage(err2)); return; }
      try {
        writeBinaryFile(outPath, data);
      } catch (e) {
        alert(t('error.write_png_failed', { message: (e && e.message ? e.message : e), path: outPath }));
        return;
      }
      alert(t('msg.exported', { path: outPath }));
    });
  });
}

// Standard base64 back to a one-character-per-byte binary string.
function base64ToBinary(text) {
  var alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  var out = [];
  var buffer = 0;
  var bits = 0;
  for (var i = 0; i < text.length; i++) {
    var ch = text.charAt(i);
    if (ch === '=') break;
    var value = alphabet.indexOf(ch);
    if (value < 0) continue;
    buffer = (buffer << 6) | value;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      out.push(String.fromCharCode((buffer >> bits) & 0xff));
    }
  }
  return out.join('');
}

// The host reads a file as one character per byte; XHR must send the bytes as a
// typed array, or the browser would UTF-8 encode everything above 0x7f.
function binaryStringToBytes(text) {
  var bytes = new Uint8Array(text.length);
  for (var i = 0; i < text.length; i++) {
    bytes[i] = text.charCodeAt(i) & 0xff;
  }
  return bytes;
}

function readDocumentBytes(app, doc, fullName) {
  var path = fullName === undefined ? doc.FullName : fullName;
  return app.FileSystem.readAsBinaryString(path);
}

// POST one document as raw bytes. `binary` selects the one-char-per-byte
// response the HTML page needs; JSON answers come back as ordinary text.
function bridgePostDocument(path, data, binary, onDone) {
  bridgeXhr('POST', path, binaryStringToBytes(data),
    { contentType: 'application/octet-stream', binary: binary },
    function (err, response) {
      onDone(err || null, response ? response.responseText : null);
    });
}

// WPS marks documents as unsaved in compatibility mode. Any command that reads
// the file from disk works on that version, so say so before going ahead. A
// Saved property that cannot be read counts as unsaved, and its host error is
// added to the confirmation so the failure is never silent.
function confirmDiskVersion(doc, actionKey, location) {
  var unsaved = true;
  var detail = '';
  if (location) {
    unsaved = location.saved === false;
    detail = location.savedError || '';
  } else {
    try {
      unsaved = doc.Saved === false;
    } catch (e) {
      unsaved = true;
      detail = e && e.message ? e.message : String(e);
    }
  }
  if (!unsaved) return true;
  try {
    var message = t('confirm.disk_version', { action: t(actionKey) });
    if (detail) message += '\n' + t('error.detail', { detail: detail });
    return wps.confirm(message);
  } catch (e2) {
    return true;
  }
}

// The failure lines of a document-level report, each prefixed with its ordinal
// and position. `limit` cuts the list short; without it every failure is
// listed. An empty list gives the empty string.
function formatFailureLines(failures, limit) {
  var count = limit === undefined ? failures.length : Math.min(limit, failures.length);
  var lines = '';
  for (var i = 0; i < count; i++) {
    lines += '\n  #' + failures[i].index + ' ' + failures[i].location + '：' + failures[i].error;
  }
  return lines;
}

// Ask for one of choices with window.prompt. Returns the chosen value, a user
// cancel, or the default with a marker that the host has no usable prompt.
function promptChoice(question, fallback, choices) {
  var answer = promptText(question, fallback);
  if (answer.status !== 'ok') return answer;
  var asked = (answer.value || '').replace(/\s/g, '').toLowerCase();
  return { status: 'ok', value: choices.indexOf(asked) >= 0 ? asked : fallback };
}

function numberingDialogSpec() {
  return {
    title: t('dialog.numbering.title'),
    fields: [
      {
        name: 'style',
        label: t('dialog.numbering.style_label'),
        type: 'select',
        value: 'plain',
        options: [
          { value: 'plain', label: t('dialog.numbering.option_plain') },
          { value: 'chapter', label: t('dialog.numbering.option_chapter') },
          { value: 'section', label: t('dialog.numbering.option_section') },
          { value: 'paragraph', label: t('dialog.numbering.option_paragraph') }
        ]
      }
    ]
  };
}

function numberEquationsWith(app, doc, style) {
  if (!confirmDiskVersion(doc, 'act.number')) return;
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    alert(t('error.read_document', { message: (e && e.message ? e.message : e) }));
    return;
  }
  var outPath = documentOutputPath(doc.Path, doc.Name, '-numbered.docx');
  bridgePostDocument('/number?style=' + style + '&side=right', data, false,
    function (err, text) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    var answer;
    try {
      answer = JSON.parse(text);
    } catch (e) {
      alert(t('error.number_unparseable', { message: (e && e.message ? e.message : e) }));
      return;
    }
    if (typeof answer.docx !== 'string') {
      alert(t('error.number_unexpected'));
      return;
    }
    try {
      writeBinaryFile(outPath, base64ToBinary(answer.docx));
    } catch (e) {
      alert(t('error.write_numbered_failed', { message: (e && e.message ? e.message : e), path: outPath }));
      return;
    }
    alert(t('msg.numbered_done',
      { count: answer.count || 0, style: style, path: outPath }));
  });
}

// Ribbon entry: number every equation of the document into a separate copy.
function OnNumberEquations(control) {
  if (busyWithDocument('busy.number_equations')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path || !doc.Name) {
    alert(withSaveRisk(t('msg.save_before_number')));
    return;
  }
  if (openWebDialog(numberingDialogSpec(), function (values) {
        if (!values) return;
        var style = choiceOr(values.style, ['plain', 'chapter', 'section', 'paragraph'], 'plain');
        numberEquationsWith(app, doc, style);
      })) return;
  var answer = promptChoice(t('dialog.numbering.style'), 'plain',
    ['plain', 'chapter', 'section', 'paragraph']
  );
  if (answer.status === 'cancel') return;
  if (answer.status === 'unavailable') {
    if (!confirmDialogUnavailable(t('dialog.fallback.numbering'))) return;
    numberEquationsWith(app, doc, 'plain');
    return;
  }
  numberEquationsWith(app, doc, answer.value);
}

function formatDialogSpec() {
  return {
    title: t('dialog.format.title'),
    fields: [
      {
        name: 'scope',
        label: t('dialog.format.scope_label'),
        type: 'select',
        value: 'document',
        options: [
          { value: 'selection', label: t('dialog.format.scope_selection') },
          { value: 'document', label: t('dialog.format.scope_document') }
        ]
      },
      {
        name: 'source',
        label: t('dialog.format.source_label'),
        type: 'select',
        value: 'preset',
        options: [
          { value: 'preset', label: t('dialog.format.source_preset') },
          { value: 'clipboard', label: t('dialog.format.source_clipboard') },
          { value: 'new-equation', label: t('dialog.format.source_new_equation') }
        ]
      },
      {
        name: 'preset',
        label: t('dialog.format.preset_label'),
        type: 'select',
        value: 'default',
        showWhen: { field: 'source', values: ['preset'] },
        options: [
          { value: 'default', label: t('dialog.format.preset_default') },
          { value: 'classic', label: t('dialog.format.preset_classic') },
          { value: 'compact', label: t('dialog.format.preset_compact') },
          { value: 'large-print', label: t('dialog.format.preset_large_print') }
        ]
      }
    ]
  };
}

function formatEquationsWith(app, doc, scope, source, preset) {
  var ordinals = [];
  var inlineCount = 0;
  if (scope === 'selection') {
    var selection = selectedEquationOrdinals(app);
    ordinals = selection.ordinals;
    inlineCount = selection.count;
    if (ordinals.length === 0) {
      alert(t('msg.no_equations_in_selection'));
      return;
    }
  }
  var query;
  if (source === 'preset') {
    query = 'preset=' + preset;
  } else {
    query = 'from=' + source;
  }
  if (scope === 'selection') {
    query += '&only=' + ordinals.join(',') + '&count=' + inlineCount +
      '&progid=' + encodeURIComponent('MathTypeRs,Equation.DSMT4');
  }
  if (!confirmDiskVersion(doc, 'act.format')) return;
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    alert(t('error.read_document', { message: (e && e.message ? e.message : e) }));
    return;
  }
  var outPath = documentOutputPath(doc.Path, doc.Name, '-formatted.docx');
  bridgePostDocument('/format-equations?' + query, data, false,
    function (err, text) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    var answer;
    try {
      answer = JSON.parse(text);
    } catch (e) {
      alert(t('error.format_unparseable', { message: (e && e.message ? e.message : e) }));
      return;
    }
    var report = answer.report || {};
    var failures = report.failures || [];
    var skipped = answer.skipped || 0;
    var skippedNote = skipped ? t('msg.skipped_note', { count: skipped }) : '';
    if (typeof answer.docx !== 'string') {
      var headline = (report.total || 0) === 0
        ? t('error.no_format_total_zero',
            { skipped: skipped ? t('msg.skipped_paren', { count: skipped }) : '' })
        : t('error.no_format_all_failed', { total: report.total });
      alert(headline + formatFailureLines(failures));
      return;
    }
    try {
      writeBinaryFile(outPath, base64ToBinary(answer.docx));
    } catch (e) {
      alert(t('error.write_formatted_failed', { message: (e && e.message ? e.message : e), path: outPath }));
      return;
    }
    var reopened = reopenDocument(app, outPath);
    var summary = t('msg.format_done', {
      scope: scope === 'selection'
        ? t('msg.format_scope_selection', { count: ordinals.length })
        : t('msg.format_scope_document'),
      source: source === 'preset' ? t('msg.format_source_preset') :
        source === 'clipboard' ? t('msg.format_source_clipboard') : t('msg.format_source_new_equation'),
      total: report.total || 0,
      succeeded: report.succeeded || 0,
      failed: failures.length,
      skipped: skippedNote,
      path: outPath,
      failures: formatFailureLines(failures),
      reopen: reopened ? t('msg.copy_opened') : t('msg.copy_open_failed', { path: outPath })
    });
    alert(summary);
  });
}

// Ribbon entry: set the preferences of the selected equations, or of every
// equation, from a style preset, the formula on the clipboard, or the editor's
// new-equation preferences. The result is a separate copy; the original stays
// as it is. Selection ordinals use the bridge's ProgID-filtered object order,
// the same order /equation uses.
function OnFormatEquations(control) {
  if (busyWithDocument('busy.format_equations')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path || !doc.Name) {
    alert(withSaveRisk(t('msg.save_before_format')));
    return;
  }
  if (openWebDialog(formatDialogSpec(), function (values) {
        if (!values) return;
        var scope = choiceOr(values.scope, ['selection', 'document'], 'document');
        var source = choiceOr(values.source, ['preset', 'clipboard', 'new-equation'], 'preset');
        var preset = source === 'preset'
          ? choiceOr(values.preset, ['default', 'classic', 'compact', 'large-print'], 'default')
          : '';
        formatEquationsWith(app, doc, scope, source, preset);
      })) return;
  var scopeAnswer = promptChoice(t('dialog.format.scope'), 'document',
    ['selection', 'document']
  );
  if (scopeAnswer.status === 'cancel') return;
  if (scopeAnswer.status === 'unavailable') {
    if (!confirmDialogUnavailable(t('dialog.fallback.format'))) return;
    formatEquationsWith(app, doc, 'document', 'preset', 'default');
    return;
  }
  if (scopeAnswer.value === 'selection') {
    var selection = selectedEquationOrdinals(app);
    if (selection.ordinals.length === 0) {
      alert(t('msg.no_equations_in_selection'));
      return;
    }
  }
  var sourceAnswer = promptChoice(t('dialog.format.source'), 'preset',
    ['preset', 'clipboard', 'new-equation']
  );
  if (sourceAnswer.status === 'cancel') return;
  if (sourceAnswer.status === 'unavailable') {
    if (!confirmDialogUnavailable(t('dialog.fallback.format'))) return;
    formatEquationsWith(app, doc, 'document', 'preset', 'default');
    return;
  }
  var preset = '';
  if (sourceAnswer.value === 'preset') {
    var presetAnswer = promptChoice(t('dialog.format.preset'), 'default',
      ['default', 'classic', 'compact', 'large-print']
    );
    if (presetAnswer.status === 'cancel') return;
    if (presetAnswer.status === 'unavailable') {
      if (!confirmDialogUnavailable(t('dialog.fallback.format'))) return;
      formatEquationsWith(app, doc, 'document', 'preset', 'default');
      return;
    }
    preset = presetAnswer.value;
  }
  formatEquationsWith(app, doc, scopeAnswer.value, sourceAnswer.value, preset);
}

function batchDialogSpec() {
  return {
    title: t('dialog.batch.title'),
    fields: [
      {
        name: 'format',
        label: t('dialog.batch.format_label'),
        type: 'select',
        value: 'omath',
        options: [
          { value: 'latex', label: t('dialog.batch.option_latex') },
          { value: 'mathml', label: t('dialog.batch.option_mathml') },
          { value: 'omath', label: t('dialog.batch.option_omath') },
          { value: 'png', label: t('dialog.batch.option_png') }
        ]
      }
    ]
  };
}

function batchConvertWith(app, doc, format) {
  if (!confirmDiskVersion(doc, 'act.batch_convert')) return;
  var data;
  try {
    data = readDocumentBytes(app, doc);
  } catch (e) {
    alert(t('error.read_document', { message: (e && e.message ? e.message : e) }));
    return;
  }
  var outPath = documentOutputPath(doc.Path, doc.Name, '-converted.docx');
  bridgePostDocument('/batch?to=' + format + '&mode=replace', data, false,
    function (err, text) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    var answer;
    try {
      answer = JSON.parse(text);
    } catch (e) {
      alert(t('error.batch_unparseable', { message: (e && e.message ? e.message : e) }));
      return;
    }
    var report = answer.report || {};
    if (report.mode !== 'replace' || typeof answer.docx !== 'string') {
      alert(t('error.batch_unexpected'));
      return;
    }
    try {
      writeBinaryFile(outPath, base64ToBinary(answer.docx));
    } catch (e) {
      alert(t('error.write_converted_failed', { message: (e && e.message ? e.message : e), path: outPath }));
      return;
    }
    var failures = report.failures || [];
    var summary = t('msg.batch_done', {
      total: report.total || 0,
      succeeded: report.succeeded || 0,
      failed: failures.length,
      path: outPath,
      failures: formatFailureLines(failures, 5),
      more: failures.length > 5 ? t('msg.batch_more_failures') : ''
    });
    alert(summary);
  });
}

// Ribbon entry: convert every equation of the document into a separate copy.
function OnBatchConvert(control) {
  if (busyWithDocument('busy.batch_convert')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc || !doc.FullName || !doc.Path || !doc.Name) {
    alert(withSaveRisk(t('msg.save_before_batch')));
    return;
  }
  if (openWebDialog(batchDialogSpec(), function (values) {
        if (!values) return;
        var format = choiceOr(values.format, ['latex', 'mathml', 'omath', 'png'], 'omath');
        batchConvertWith(app, doc, format);
      })) return;
  var answer = promptChoice(t('dialog.batch.format'), 'omath',
    ['latex', 'mathml', 'omath', 'png']
  );
  if (answer.status === 'cancel') return;
  if (answer.status === 'unavailable') {
    if (!confirmDialogUnavailable(t('dialog.fallback.batch'))) return;
    batchConvertWith(app, doc, 'omath');
    return;
  }
  batchConvertWith(app, doc, answer.value);
}


// Ribbon entry: export the whole document as one self-contained web page.
function OnExportHtml(control) {
  if (busyWithDocument('busy.export_html')) return;
  var app = hostApp();
  var doc = app.ActiveDocument;
  if (!doc) {
    alert(withSaveRisk(t('msg.save_before_export_html')));
    return;
  }
  var where = documentLocation(doc);
  if (where.error) {
    alert(withSaveRisk(t('error.document_location_unreadable', { message: where.error })));
    return;
  }
  if (!where.fullName || !where.path || !where.name) {
    alert(withSaveRisk(t('msg.save_before_export_html')));
    return;
  }
  if (!confirmDiskVersion(doc, 'act.export_html', where)) return;
  var data;
  try {
    data = readDocumentBytes(app, doc, where.fullName);
  } catch (e) {
    alert(t('error.read_document', { message: (e && e.message ? e.message : e) }));
    return;
  }
  var outPath = documentOutputPath(where.path, where.name, '.html');
  bridgePostDocument('/export-html', data, true, function (err, html) {
    if (err) { alert(bridgeFailureMessage(err)); return; }
    try {
      writeBinaryFile(outPath, html);
    } catch (e) {
      alert(t('error.write_html_failed', { message: (e && e.message ? e.message : e), path: outPath }));
      return;
    }
    alert(t('msg.exported', { path: outPath }));
  });
}

// Where WPS exposes them, hook the document events: a double click edits the
// object outright, and selecting one explains what to do.
function registerActivationEvents() {
  function hook(name, handler) {
    try {
      if (typeof wps !== 'undefined' && wps.ApiEvent && wps.ApiEvent.AddApiEventListener) {
        wps.ApiEvent.AddApiEventListener(name, handler);
        return true;
      }
    } catch (e) { /* fall through */ }
    try {
      if (typeof Application !== 'undefined' && Application.ApiEvent &&
          Application.ApiEvent.AddApiEventListener) {
        Application.ApiEvent.AddApiEventListener(name, handler);
        return true;
      }
    } catch (e2) { /* this build does not expose the event */ }
    return false;
  }
  var doubleClick = hook('WindowBeforeDoubleClick', function () {
    var app = hostApp();
    var index = selectedEquationOrdinal(app);
    if (index === 0) return;
    try { if (typeof wps !== 'undefined' && wps.ApiEvent) wps.ApiEvent.Cancel = true; } catch (e) {}
    // Closing the document inside the handler would leave the host dispatching
    // the double click against it, so wait until the event has returned.
    setTimeout(function () { activateEquationObject(app, index); }, 0);
  });
  var selection = hook('WindowSelectionChange', function () {
    var app = hostApp();
    if (selectedEquationOrdinal(app) > 0) {
      console.log('[MathTypeRs] 公式对象已选中：双击或点“编辑公式”进入编辑。');
    }
  });
  if (doubleClick || selection) {
    console.log('[MathTypeRs] 激活事件已注册（双击=' + doubleClick + '，选区=' + selection + '）。');
  }
}
