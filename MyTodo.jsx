import { useState, useMemo } from "react";
import {
  Plus, Search, CheckCircle2, Circle, Trash2, Edit2,
  Calendar, Sun, Moon, X, ChevronRight, ChevronDown,
  Inbox, AlertCircle, Download, Upload, BarChart2,
  Flame, Tag, MoreHorizontal
} from "lucide-react";

// ─── Sample Data ───────────────────────────────────────────────────────────────

const INITIAL_CATEGORIES = [
  { id: "cat1", name: "업무",   color: "#6366f1" },
  { id: "cat2", name: "개인",   color: "#10b981" },
  { id: "cat3", name: "학습",   color: "#f59e0b" },
];

const today = new Date();
const fmt   = (d) => d.toISOString().split("T")[0];
const addD  = (n) => { const d = new Date(today); d.setDate(d.getDate() + n); return fmt(d); };

const INITIAL_TODOS = [
  {
    id: "t1", title: "프로젝트 A 기획서 작성", note: "1분기 목표 포함",
    categoryId: "cat1", priority: "high",   status: "pending", dueDate: addD(2),
    recurrence: "none",
    subtasks: [
      { id: "s1", title: "목차 작성",   done: true  },
      { id: "s2", title: "내용 작성",   done: false },
      { id: "s3", title: "검토 및 배포", done: false },
    ],
  },
  {
    id: "t2", title: "주간 보고 초안 작성", note: "",
    categoryId: "cat1", priority: "medium", status: "pending", dueDate: addD(5),
    recurrence: "weekly", subtasks: [],
  },
  {
    id: "t3", title: "운동하기", note: "30분 유산소 + 스트레칭",
    categoryId: "cat2", priority: "low",    status: "done",    dueDate: fmt(today),
    recurrence: "daily", subtasks: [],
  },
  {
    id: "t4", title: "책 읽기 (30분)", note: "",
    categoryId: "cat3", priority: "none",   status: "pending", dueDate: addD(-1),
    recurrence: "none", subtasks: [],
  },
  {
    id: "t5", title: "React 강의 수강", note: "3강까지 완료 목표",
    categoryId: "cat3", priority: "medium", status: "pending", dueDate: addD(10),
    recurrence: "none", subtasks: [
      { id: "s4", title: "1강 시청", done: true  },
      { id: "s5", title: "2강 시청", done: true  },
      { id: "s6", title: "3강 시청", done: false },
    ],
  },
  {
    id: "t6", title: "마트 장보기", note: "우유, 달걀, 과일",
    categoryId: "cat2", priority: "low",    status: "pending", dueDate: addD(1),
    recurrence: "none", subtasks: [],
  },
];

// ─── Constants ─────────────────────────────────────────────────────────────────

const PRIORITY = {
  high:   { label: "높음", dot: "#ef4444", bg: "rgba(239,68,68,0.12)",   fg: "#f87171" },
  medium: { label: "중간", dot: "#f59e0b", bg: "rgba(245,158,11,0.12)",  fg: "#fbbf24" },
  low:    { label: "낮음", dot: "#22c55e", bg: "rgba(34,197,94,0.12)",   fg: "#4ade80" },
  none:   { label: "없음", dot: "#6b7280", bg: "rgba(107,114,128,0.10)", fg: "#9ca3af" },
};

const RECURRENCE_LABEL = { none: "", daily: "매일", weekly: "매주", monthly: "매월" };

function getDDay(dateStr) {
  if (!dateStr) return null;
  const due = new Date(dateStr); due.setHours(0,0,0,0);
  const now = new Date();        now.setHours(0,0,0,0);
  const diff = Math.round((due - now) / 864e5);
  if (diff === 0) return { label: "오늘",         overdue: false, today: true  };
  if (diff  >  0) return { label: `D-${diff}`,   overdue: false, today: false };
  return              { label: `D+${-diff}`,  overdue: true,  today: false };
}

function uid() { return "t" + Date.now() + Math.random().toString(36).slice(2, 6); }

// ─── Theme tokens ──────────────────────────────────────────────────────────────

function tk(dark) {
  return dark
    ? {
        bg:      "#0d1117",
        sidebar: "#161b22",
        card:    "#1c2128",
        border:  "#30363d",
        text:    "#e6edf3",
        sub:     "#8b949e",
        hover:   "rgba(255,255,255,0.04)",
        inputBg: "#0d1117",
        accent:  "#6366f1",
        accentH: "#818cf8",
        modalBg: "#1c2128",
      }
    : {
        bg:      "#f0f2f5",
        sidebar: "#ffffff",
        card:    "#ffffff",
        border:  "#e2e8f0",
        text:    "#1e293b",
        sub:     "#64748b",
        hover:   "rgba(0,0,0,0.04)",
        inputBg: "#f8fafc",
        accent:  "#6366f1",
        accentH: "#4f46e5",
        modalBg: "#ffffff",
      };
}

// ─── Main Component ────────────────────────────────────────────────────────────

export default function MyTodo() {
  const [dark,           setDark]           = useState(true);
  const [todos,          setTodos]          = useState(INITIAL_TODOS);
  const [categories,     setCategories]     = useState(INITIAL_CATEGORIES);
  const [activeTab,      setActiveTab]      = useState("all");
  const [selectedCat,    setSelectedCat]    = useState(null);
  const [search,         setSearch]         = useState("");
  const [sortBy,         setSortBy]         = useState("created");
  const [filterPriority, setFilterPriority] = useState("all");
  const [expandedTodos,  setExpandedTodos]  = useState({ t1: true });
  const [showModal,      setShowModal]      = useState(false);
  const [editTodo,       setEditTodo]       = useState(null);
  const [showStats,      setShowStats]      = useState(false);
  const [activeMore,     setActiveMore]     = useState(null);

  const [form, setForm] = useState({
    title: "", note: "", categoryId: "cat1",
    priority: "none", dueDate: "", recurrence: "none",
  });

  const t = tk(dark);

  // ── Derived stats ───────────────────────────────────────────────────────────

  const todayStr   = fmt(today);
  const todayItems = todos.filter(x => x.dueDate === todayStr);
  const todayDone  = todayItems.filter(x => x.status === "done").length;
  const totalDone  = todos.filter(x => x.status === "done").length;

  const catStats = categories.map(c => ({
    ...c,
    total: todos.filter(x => x.categoryId === c.id).length,
    done:  todos.filter(x => x.categoryId === c.id && x.status === "done").length,
  }));

  // ── Filtered list ───────────────────────────────────────────────────────────

  const filtered = useMemo(() => {
    let list = [...todos];
    if (activeTab === "pending") list = list.filter(x => x.status === "pending");
    if (activeTab === "done")    list = list.filter(x => x.status === "done");
    if (selectedCat)             list = list.filter(x => x.categoryId === selectedCat);
    if (filterPriority !== "all") list = list.filter(x => x.priority === filterPriority);
    if (search.trim()) {
      const q = search.toLowerCase();
      list = list.filter(x => x.title.toLowerCase().includes(q) || x.note.toLowerCase().includes(q));
    }
    const pOrd = { high: 0, medium: 1, low: 2, none: 3 };
    if (sortBy === "priority") list.sort((a,b) => pOrd[a.priority] - pOrd[b.priority]);
    if (sortBy === "dueDate")  list.sort((a,b) => (a.dueDate||"9999") < (b.dueDate||"9999") ? -1 : 1);
    return list;
  }, [todos, activeTab, selectedCat, filterPriority, search, sortBy]);

  // ── Actions ─────────────────────────────────────────────────────────────────

  const toggleTodo = (id) =>
    setTodos(prev => prev.map(x =>
      x.id === id ? { ...x, status: x.status === "done" ? "pending" : "done" } : x
    ));

  const deleteTodo = (id) => setTodos(prev => prev.filter(x => x.id !== id));

  const deleteDone = () => setTodos(prev => prev.filter(x => x.status !== "done"));

  const toggleSub = (todoId, subId) =>
    setTodos(prev => prev.map(x =>
      x.id === todoId
        ? { ...x, subtasks: x.subtasks.map(s => s.id === subId ? { ...s, done: !s.done } : s) }
        : x
    ));

  const toggleExpand = (id) =>
    setExpandedTodos(prev => ({ ...prev, [id]: !prev[id] }));

  const openAdd = () => {
    setForm({ title: "", note: "", categoryId: categories[0]?.id || "", priority: "none", dueDate: "", recurrence: "none" });
    setEditTodo(null);
    setShowModal(true);
  };

  const openEdit = (todo) => {
    setForm({ title: todo.title, note: todo.note, categoryId: todo.categoryId,
              priority: todo.priority, dueDate: todo.dueDate || "", recurrence: todo.recurrence || "none" });
    setEditTodo(todo);
    setShowModal(true);
    setActiveMore(null);
  };

  const saveModal = () => {
    if (!form.title.trim()) return;
    if (editTodo) {
      setTodos(prev => prev.map(x => x.id === editTodo.id ? { ...x, ...form } : x));
    } else {
      setTodos(prev => [...prev, { id: uid(), ...form, status: "pending", subtasks: [] }]);
    }
    setShowModal(false);
  };

  const exportJSON = () => {
    const data = JSON.stringify({ todos, categories }, null, 2);
    const blob = new Blob([data], { type: "application/json" });
    const url  = URL.createObjectURL(blob);
    const a    = document.createElement("a");
    a.href = url; a.download = "mytodo-backup.json"; a.click();
    URL.revokeObjectURL(url);
  };

  // ─── Styles ─────────────────────────────────────────────────────────────────

  const s = {
    wrap:     { display:"flex", height:"100vh", background:t.bg, color:t.text, fontFamily:"'JetBrains Mono','Fira Code','Courier New',monospace", overflow:"hidden" },
    sidebar:  { width:220, display:"flex", flexDirection:"column", background:t.sidebar, borderRight:`1px solid ${t.border}`, flexShrink:0 },
    main:     { flex:1, display:"flex", flexDirection:"column", overflow:"hidden" },
    logo:     { padding:"14px 16px", borderBottom:`1px solid ${t.border}`, display:"flex", alignItems:"center", gap:10 },
    logoIcon: { width:28, height:28, borderRadius:8, background:"#6366f1", display:"flex", alignItems:"center", justifyContent:"center", color:"#fff", fontSize:14, fontWeight:700 },
    navBtn:   (active) => ({
      display:"flex", alignItems:"center", gap:8, width:"100%", padding:"6px 10px",
      borderRadius:8, fontSize:12, cursor:"pointer", border:"none", textAlign:"left",
      background: active ? "rgba(99,102,241,0.15)" : "transparent",
      color:      active ? "#818cf8" : t.sub,
      transition:"all 0.15s",
    }),
    badge:    { fontSize:10, padding:"1px 6px", borderRadius:99, background: dark?"#21262d":"#f1f5f9", color:t.sub },
    sectionLabel: { fontSize:10, fontWeight:700, letterSpacing:"0.1em", textTransform:"uppercase", color:t.sub, padding:"8px 12px 4px" },
    toolbar:  { display:"flex", alignItems:"center", gap:8, padding:"10px 14px", borderBottom:`1px solid ${t.border}`, flexShrink:0 },
    searchWrap: { display:"flex", alignItems:"center", gap:6, flex:1, maxWidth:280, padding:"6px 10px", borderRadius:8, border:`1px solid ${t.border}`, background:t.inputBg },
    select:   { fontSize:12, padding:"6px 10px", borderRadius:8, border:`1px solid ${t.border}`, background:t.inputBg, color:t.text, outline:"none", cursor:"pointer" },
    tabs:     { display:"flex", gap:2, padding:"0 14px", borderBottom:`1px solid ${t.border}`, flexShrink:0 },
    tab:      (active) => ({
      padding:"9px 14px", fontSize:12, cursor:"pointer", border:"none", borderBottom:`2px solid ${active?"#6366f1":"transparent"}`,
      background:"transparent", color:active?"#818cf8":t.sub, transition:"all 0.15s", marginBottom:-1,
    }),
    list:     { flex:1, overflowY:"auto", padding:"10px 14px", display:"flex", flexDirection:"column", gap:6 },
    todoCard: (done) => ({
      borderRadius:12, border:`1px solid ${t.border}`, background:t.card,
      opacity: done ? 0.65 : 1, transition:"opacity 0.2s",
      overflow:"hidden",
    }),
    todoRow:  { display:"flex", alignItems:"flex-start", gap:10, padding:"10px 12px", cursor:"default" },
    checkBtn: { flexShrink:0, marginTop:1, background:"none", border:"none", cursor:"pointer", padding:0, color:t.sub, display:"flex" },
    metaRow:  { display:"flex", alignItems:"center", gap:10, marginTop:6, flexWrap:"wrap" },
    pill:     (bg, fg) => ({ fontSize:10, fontWeight:600, padding:"2px 7px", borderRadius:99, background:bg, color:fg }),
    subBar:   { width:80, height:4, borderRadius:99, background: dark?"#30363d":"#e2e8f0", overflow:"hidden", marginTop:6 },
    subFill:  (pct) => ({ width:`${pct}%`, height:"100%", background:"#6366f1", borderRadius:99, transition:"width 0.3s" }),
    actionBtn:(color) => ({ background:"none", border:"none", cursor:"pointer", padding:"3px 5px", borderRadius:6, color:t.sub, display:"flex", transition:"color 0.15s" }),
    subtaskRow: { display:"flex", alignItems:"center", gap:8, padding:"6px 12px 6px 40px", borderTop:`1px solid ${t.border}` },
    statsPanel: { padding:"12px 16px", borderTop:`1px solid ${t.border}` },
    progressWrap: { height:5, borderRadius:99, background:dark?"#21262d":"#e2e8f0", overflow:"hidden", marginTop:4 },
    progressFill: (pct, color="#6366f1") => ({ width:`${pct}%`, height:"100%", background:color, borderRadius:99, transition:"width 0.4s" }),
    modal:    { position:"fixed", inset:0, background:"rgba(0,0,0,0.6)", backdropFilter:"blur(4px)", display:"flex", alignItems:"center", justifyContent:"center", zIndex:50, padding:16 },
    modalBox: { width:"100%", maxWidth:460, borderRadius:16, border:`1px solid ${t.border}`, background:t.modalBg, boxShadow:"0 24px 64px rgba(0,0,0,0.5)" },
    modalH:   { display:"flex", alignItems:"center", justifyContent:"space-between", padding:"14px 16px", borderBottom:`1px solid ${t.border}` },
    label:    { fontSize:10, fontWeight:700, letterSpacing:"0.08em", textTransform:"uppercase", color:t.sub, display:"block", marginBottom:4 },
    input:    { width:"100%", padding:"8px 12px", borderRadius:8, border:`1px solid ${t.border}`, background:t.inputBg, color:t.text, fontSize:13, outline:"none", boxSizing:"border-box", fontFamily:"inherit" },
    iconBtn:  { background:"none", border:"none", cursor:"pointer", padding:"5px 7px", borderRadius:8, color:t.sub, display:"flex", transition:"color 0.15s" },
    addBtn:   { display:"flex", alignItems:"center", gap:6, padding:"6px 14px", background:"#6366f1", color:"#fff", border:"none", borderRadius:8, fontSize:12, fontWeight:700, cursor:"pointer", transition:"background 0.15s", flexShrink:0 },
  };

  // ─── Nav counts ─────────────────────────────────────────────────────────────

  const navItems = [
    { id:"all",     label:"전체",   count: todos.length },
    { id:"pending", label:"진행중", count: todos.filter(x=>x.status==="pending").length },
    { id:"done",    label:"완료",   count: todos.filter(x=>x.status==="done").length },
  ];

  // ─── Render ──────────────────────────────────────────────────────────────────

  return (
    <div style={s.wrap} onClick={() => setActiveMore(null)}>

      {/* ── Sidebar ── */}
      <aside style={s.sidebar}>

        {/* Logo */}
        <div style={s.logo}>
          <div style={s.logoIcon}>✓</div>
          <span style={{ fontWeight:700, fontSize:15, letterSpacing:"-0.03em" }}>MyTodo</span>
        </div>

        {/* Nav */}
        <div style={{ padding:"8px 8px 0" }}>
          {navItems.map(item => (
            <button
              key={item.id}
              style={s.navBtn(activeTab === item.id && !selectedCat)}
              onClick={() => { setActiveTab(item.id); setSelectedCat(null); }}
            >
              {item.id === "all"     && <Inbox       size={13}/>}
              {item.id === "pending" && <Circle      size={13}/>}
              {item.id === "done"    && <CheckCircle2 size={13}/>}
              <span style={{ flex:1 }}>{item.label}</span>
              <span style={s.badge}>{item.count}</span>
            </button>
          ))}
        </div>

        {/* Categories */}
        <div style={{ padding:"0 8px", marginTop:4 }}>
          <div style={s.sectionLabel}>카테고리</div>
          {categories.map(cat => {
            const cnt = todos.filter(x => x.categoryId === cat.id).length;
            return (
              <button
                key={cat.id}
                style={s.navBtn(selectedCat === cat.id)}
                onClick={() => { setSelectedCat(cat.id); setActiveTab("all"); }}
              >
                <span style={{ width:8, height:8, borderRadius:"50%", background:cat.color, flexShrink:0 }}/>
                <span style={{ flex:1 }}>{cat.name}</span>
                <span style={s.badge}>{cnt}</span>
              </button>
            );
          })}
        </div>

        {/* Stats toggle */}
        <div style={{ padding:"0 8px", marginTop:4 }}>
          <div style={s.sectionLabel}>통계</div>
          <button style={s.navBtn(showStats)} onClick={() => setShowStats(!showStats)}>
            <BarChart2 size={13}/>
            <span style={{ flex:1 }}>진행 현황</span>
            {showStats ? <ChevronDown size={11}/> : <ChevronRight size={11}/>}
          </button>
        </div>

        {/* Stats panel */}
        {showStats && (
          <div style={{ padding:"4px 14px 8px" }}>
            {catStats.map(c => (
              <div key={c.id} style={{ marginBottom:10 }}>
                <div style={{ display:"flex", justifyContent:"space-between", fontSize:11, color:t.sub, marginBottom:3 }}>
                  <span style={{ color:c.color, fontWeight:600 }}>{c.name}</span>
                  <span>{c.done}/{c.total}</span>
                </div>
                <div style={s.progressWrap}>
                  <div style={s.progressFill(c.total ? (c.done/c.total)*100 : 0, c.color)}/>
                </div>
              </div>
            ))}
          </div>
        )}

        {/* Streak + today progress */}
        <div style={{ marginTop:"auto", padding:"12px 14px", borderTop:`1px solid ${t.border}` }}>
          <div style={{ display:"flex", alignItems:"center", justifyContent:"space-between", marginBottom:6 }}>
            <span style={{ fontSize:11, color:t.sub }}>오늘 {todayDone}/{todayItems.length}</span>
            <span style={{ fontSize:11, color:"#f59e0b", display:"flex", alignItems:"center", gap:3 }}>
              <Flame size={12}/> 3일 연속
            </span>
          </div>
          <div style={s.progressWrap}>
            <div style={s.progressFill(todayItems.length ? (todayDone/todayItems.length)*100 : 0)}/>
          </div>
          <div style={{ fontSize:10, color:t.sub, marginTop:6 }}>전체 {totalDone}/{todos.length} 완료</div>
        </div>
      </aside>

      {/* ── Main ── */}
      <main style={s.main}>

        {/* Toolbar */}
        <div style={s.toolbar}>
          {/* Search */}
          <div style={s.searchWrap}>
            <Search size={12} color={t.sub}/>
            <input
              value={search}
              onChange={e => setSearch(e.target.value)}
              placeholder="검색..."
              style={{ flex:1, background:"transparent", border:"none", outline:"none", fontSize:12, color:t.text, fontFamily:"inherit" }}
            />
            {search && (
              <button style={{ background:"none", border:"none", cursor:"pointer", padding:0, display:"flex", color:t.sub }} onClick={() => setSearch("")}>
                <X size={11}/>
              </button>
            )}
          </div>

          {/* Sort */}
          <select style={s.select} value={sortBy} onChange={e => setSortBy(e.target.value)}>
            <option value="created">생성일순</option>
            <option value="dueDate">마감일순</option>
            <option value="priority">우선순위순</option>
          </select>

          {/* Priority filter */}
          <select style={s.select} value={filterPriority} onChange={e => setFilterPriority(e.target.value)}>
            <option value="all">전체 우선순위</option>
            <option value="high">높음</option>
            <option value="medium">중간</option>
            <option value="low">낮음</option>
          </select>

          <div style={{ flex:1 }}/>

          {/* Export */}
          <button style={s.iconBtn} title="JSON 내보내기" onClick={exportJSON}>
            <Download size={14}/>
          </button>

          {/* Dark mode */}
          <button style={s.iconBtn} onClick={() => setDark(!dark)}>
            {dark ? <Sun size={14}/> : <Moon size={14}/>}
          </button>

          {/* Add */}
          <button style={s.addBtn} onClick={openAdd}>
            <Plus size={13}/> 새 할일
          </button>
        </div>

        {/* Tabs */}
        <div style={s.tabs}>
          {navItems.map(tab => (
            <button
              key={tab.id}
              style={s.tab(activeTab === tab.id && !selectedCat)}
              onClick={() => { setActiveTab(tab.id); setSelectedCat(null); }}
            >
              {tab.label}
              <span style={{ ...s.badge, marginLeft:6 }}>{tab.count}</span>
            </button>
          ))}
          {selectedCat && (
            <button
              style={{ ...s.tab(true), color:t.accentH }}
              onClick={() => {}}
            >
              {categories.find(c=>c.id===selectedCat)?.name}
              <button
                onClick={() => setSelectedCat(null)}
                style={{ background:"none", border:"none", cursor:"pointer", padding:"0 0 0 4px", color:t.sub, display:"inline-flex", verticalAlign:"middle" }}
              >
                <X size={10}/>
              </button>
            </button>
          )}
          {/* Clear done button */}
          {todos.some(x => x.status === "done") && (
            <button
              style={{ ...s.navBtn(false), fontSize:11, marginLeft:"auto", padding:"4px 8px", width:"auto", color:"#f87171" }}
              onClick={deleteDone}
            >
              완료 항목 삭제
            </button>
          )}
        </div>

        {/* Todo List */}
        <div style={s.list}>
          {filtered.length === 0 && (
            <div style={{ display:"flex", flexDirection:"column", alignItems:"center", justifyContent:"center", height:180, gap:8, color:t.sub }}>
              <Inbox size={36} style={{ opacity:0.25 }}/>
              <span style={{ fontSize:13 }}>할일이 없습니다</span>
            </div>
          )}

          {filtered.map(todo => {
            const cat      = categories.find(c => c.id === todo.categoryId);
            const dday     = getDDay(todo.dueDate);
            const p        = PRIORITY[todo.priority];
            const isDone   = todo.status === "done";
            const hasSubs  = todo.subtasks.length > 0;
            const subDone  = todo.subtasks.filter(s => s.done).length;
            const expanded = expandedTodos[todo.id];
            const isMore   = activeMore === todo.id;

            return (
              <div key={todo.id} style={s.todoCard(isDone)}>
                <div
                  style={s.todoRow}
                  onMouseEnter={e => e.currentTarget.style.background = t.hover}
                  onMouseLeave={e => e.currentTarget.style.background = "transparent"}
                >
                  {/* Checkbox */}
                  <button style={s.checkBtn} onClick={() => toggleTodo(todo.id)}>
                    {isDone
                      ? <CheckCircle2 size={17} color="#6366f1"/>
                      : <Circle       size={17} color={t.sub}/>
                    }
                  </button>

                  {/* Content */}
                  <div style={{ flex:1, minWidth:0 }}>
                    {/* Title row */}
                    <div style={{ display:"flex", alignItems:"center", gap:8, flexWrap:"wrap" }}>
                      <span style={{ fontSize:13, fontWeight:600, textDecoration:isDone?"line-through":"none", color:isDone?t.sub:t.text }}>
                        {todo.title}
                      </span>
                      {todo.priority !== "none" && (
                        <span style={s.pill(p.bg, p.fg)}>{p.label}</span>
                      )}
                      {todo.recurrence !== "none" && (
                        <span style={{ fontSize:10, color:t.sub }}>↻ {RECURRENCE_LABEL[todo.recurrence]}</span>
                      )}
                    </div>

                    {/* Note */}
                    {todo.note && (
                      <p style={{ fontSize:11, color:t.sub, marginTop:2, overflow:"hidden", textOverflow:"ellipsis", whiteSpace:"nowrap" }}>
                        {todo.note}
                      </p>
                    )}

                    {/* Meta */}
                    <div style={s.metaRow}>
                      {cat && (
                        <span style={{ display:"flex", alignItems:"center", gap:4, fontSize:10, color:cat.color, fontWeight:600 }}>
                          <span style={{ width:6, height:6, borderRadius:"50%", background:cat.color, display:"inline-block" }}/>
                          {cat.name}
                        </span>
                      )}
                      {dday && (
                        <span style={{ display:"flex", alignItems:"center", gap:3, fontSize:10, fontWeight:700, color: dday.overdue?"#f87171": dday.today?"#fbbf24":t.sub }}>
                          <Calendar size={10}/>
                          {dday.label}
                          {dday.overdue && <AlertCircle size={10}/>}
                        </span>
                      )}
                      {hasSubs && (
                        <button
                          style={{ background:"none", border:"none", cursor:"pointer", display:"flex", alignItems:"center", gap:3, fontSize:10, color:t.sub, padding:0, fontFamily:"inherit" }}
                          onClick={() => toggleExpand(todo.id)}
                        >
                          {expanded ? <ChevronDown size={10}/> : <ChevronRight size={10}/>}
                          {subDone}/{todo.subtasks.length} 완료
                        </button>
                      )}
                    </div>

                    {/* Subtask progress bar */}
                    {hasSubs && (
                      <div style={s.subBar}>
                        <div style={s.subFill(todo.subtasks.length ? (subDone/todo.subtasks.length)*100 : 0)}/>
                      </div>
                    )}
                  </div>

                  {/* Actions */}
                  <div style={{ display:"flex", gap:2, flexShrink:0, position:"relative" }} onClick={e => e.stopPropagation()}>
                    <button
                      style={s.actionBtn()}
                      title="수정"
                      onClick={() => openEdit(todo)}
                      onMouseEnter={e => e.currentTarget.style.color="#818cf8"}
                      onMouseLeave={e => e.currentTarget.style.color=t.sub}
                    >
                      <Edit2 size={13}/>
                    </button>
                    <button
                      style={s.actionBtn()}
                      title="삭제"
                      onClick={() => deleteTodo(todo.id)}
                      onMouseEnter={e => e.currentTarget.style.color="#f87171"}
                      onMouseLeave={e => e.currentTarget.style.color=t.sub}
                    >
                      <Trash2 size={13}/>
                    </button>
                  </div>
                </div>

                {/* Subtasks */}
                {expanded && hasSubs && todo.subtasks.map(sub => (
                  <div key={sub.id} style={s.subtaskRow}>
                    <button
                      style={{ background:"none", border:"none", cursor:"pointer", padding:0, display:"flex", color: sub.done?"#6366f1":t.sub }}
                      onClick={() => toggleSub(todo.id, sub.id)}
                    >
                      {sub.done ? <CheckCircle2 size={13}/> : <Circle size={13}/>}
                    </button>
                    <span style={{ fontSize:12, color: sub.done?t.sub:t.text, textDecoration:sub.done?"line-through":"none" }}>
                      {sub.title}
                    </span>
                  </div>
                ))}
              </div>
            );
          })}
        </div>
      </main>

      {/* ── Add/Edit Modal ── */}
      {showModal && (
        <div style={s.modal} onClick={() => setShowModal(false)}>
          <div style={s.modalBox} onClick={e => e.stopPropagation()}>

            <div style={s.modalH}>
              <span style={{ fontSize:14, fontWeight:700 }}>{editTodo ? "할일 수정" : "새 할일 추가"}</span>
              <button style={s.iconBtn} onClick={() => setShowModal(false)}>
                <X size={16}/>
              </button>
            </div>

            <div style={{ padding:"16px", display:"flex", flexDirection:"column", gap:12 }}>

              {/* Title */}
              <div>
                <label style={s.label}>제목 *</label>
                <input
                  style={s.input}
                  value={form.title}
                  onChange={e => setForm({ ...form, title: e.target.value })}
                  placeholder="할일을 입력하세요"
                  autoFocus
                  onKeyDown={e => e.key === "Enter" && saveModal()}
                  onFocus={e => e.target.style.borderColor="#6366f1"}
                  onBlur={e => e.target.style.borderColor=t.border}
                />
              </div>

              {/* Note */}
              <div>
                <label style={s.label}>메모</label>
                <textarea
                  style={{ ...s.input, resize:"none", lineHeight:1.5 }}
                  value={form.note}
                  onChange={e => setForm({ ...form, note: e.target.value })}
                  placeholder="추가 메모..."
                  rows={2}
                  onFocus={e => e.target.style.borderColor="#6366f1"}
                  onBlur={e => e.target.style.borderColor=t.border}
                />
              </div>

              {/* Row: Category + Priority */}
              <div style={{ display:"grid", gridTemplateColumns:"1fr 1fr", gap:10 }}>
                <div>
                  <label style={s.label}>카테고리</label>
                  <select
                    style={{ ...s.input, cursor:"pointer" }}
                    value={form.categoryId}
                    onChange={e => setForm({ ...form, categoryId: e.target.value })}
                  >
                    <option value="">없음</option>
                    {categories.map(c => <option key={c.id} value={c.id}>{c.name}</option>)}
                  </select>
                </div>
                <div>
                  <label style={s.label}>우선순위</label>
                  <select
                    style={{ ...s.input, cursor:"pointer" }}
                    value={form.priority}
                    onChange={e => setForm({ ...form, priority: e.target.value })}
                  >
                    <option value="none">없음</option>
                    <option value="high">🔴 높음</option>
                    <option value="medium">🟡 중간</option>
                    <option value="low">🟢 낮음</option>
                  </select>
                </div>
              </div>

              {/* Row: DueDate + Recurrence */}
              <div style={{ display:"grid", gridTemplateColumns:"1fr 1fr", gap:10 }}>
                <div>
                  <label style={s.label}>마감일</label>
                  <input
                    type="date"
                    style={{ ...s.input, cursor:"pointer" }}
                    value={form.dueDate}
                    onChange={e => setForm({ ...form, dueDate: e.target.value })}
                    onFocus={e => e.target.style.borderColor="#6366f1"}
                    onBlur={e => e.target.style.borderColor=t.border}
                  />
                </div>
                <div>
                  <label style={s.label}>반복</label>
                  <select
                    style={{ ...s.input, cursor:"pointer" }}
                    value={form.recurrence}
                    onChange={e => setForm({ ...form, recurrence: e.target.value })}
                  >
                    <option value="none">없음</option>
                    <option value="daily">매일</option>
                    <option value="weekly">매주</option>
                    <option value="monthly">매월</option>
                  </select>
                </div>
              </div>
            </div>

            {/* Footer */}
            <div style={{ display:"flex", justifyContent:"flex-end", gap:8, padding:"12px 16px", borderTop:`1px solid ${t.border}` }}>
              <button
                style={{ padding:"7px 16px", borderRadius:8, border:`1px solid ${t.border}`, background:"transparent", color:t.sub, fontSize:12, cursor:"pointer", fontFamily:"inherit" }}
                onClick={() => setShowModal(false)}
              >
                취소
              </button>
              <button
                style={{ padding:"7px 18px", borderRadius:8, border:"none", background: form.title.trim()?"#6366f1":"#4b5563", color:"#fff", fontSize:12, fontWeight:700, cursor: form.title.trim()?"pointer":"not-allowed", fontFamily:"inherit", opacity: form.title.trim()?1:0.5 }}
                onClick={saveModal}
                disabled={!form.title.trim()}
              >
                {editTodo ? "저장" : "추가"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
