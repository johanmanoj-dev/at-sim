<script lang="ts">
  import AttendanceCalendar from "./components/AttendanceCalendar.svelte";
  import LoadingSkeleton from "./components/LoadingSkeleton.svelte";
  import LoginScreen from "./components/LoginScreen.svelte";
  import SubjectSummary from "./components/SubjectSummary.svelte";
  import TopBar from "./components/TopBar.svelte";
  import { ApiError, fetchCalendarMonth, syncAttendance } from "./lib/api";
  import {
    computeSimulatedSubjects,
    daysInMonth,
    formatDateStr,
    type WeekdayName
  } from "./lib/simulator";
  import {
    clearCredentials,
    clearSnapshot,
    loadCachedCalendars,
    loadCredentials,
    loadSnapshot,
    loadSnapshotOwner,
    monthKey,
    saveCachedCalendar,
    saveCredentials,
    saveSnapshot
  } from "./lib/storage";
  import type { CalendarGrid, SavedCredentials, SyncResponse } from "./lib/types";

  const initialCreds = loadCredentials();
  let savedCreds = $state<SavedCredentials | null>(initialCreds);
  const initialSnapshot = loadSnapshot();
  let activeOwner = $state<string | null>(
    initialCreds?.username ?? loadSnapshotOwner()
  );

  let credentials = $state<SavedCredentials | null>(initialCreds);
  let data = $state<SyncResponse | null>(initialSnapshot);
  let cachedCalendars = $state<Record<string, CalendarGrid>>(loadCachedCalendars());

  let loading = $state(false);
  let loadingMonth = $state(false);
  let pendingUsername = $state<string | null>(null);
  let showLoadingShell = $state(false);
  let loginAttemptId = 0;
  let error = $state<string | null>(null);

  let selectedYear = $state(initialSnapshot?.calendar.year ?? new Date().getFullYear());
  let selectedMonth = $state(initialSnapshot?.calendar.month ?? new Date().getMonth() + 1);

  let simulateMode = $state(false);
  let simulatedMap = $state<Record<string, { code: string | null; name: string | null }>>({});
  let saturdayOverrides = $state<Record<string, WeekdayName>>({});

  $effect(() => {
    if (initialSnapshot && initialSnapshot.calendar) {
      saveCachedCalendar(initialSnapshot.calendar, activeOwner);
      cachedCalendars = loadCachedCalendars();
    }
  });

  const activeCalendarGrid = $derived.by(() => {
    if (!data) return null;
    const key = monthKey(data.current_semester, selectedYear, selectedMonth, activeOwner);
    if (cachedCalendars[key]) return cachedCalendars[key];
    if (
      data.calendar.year === selectedYear &&
      data.calendar.month === selectedMonth
    ) {
      return data.calendar;
    }
    return null;
  });

  const simulatedSubjects = $derived(
    data ? computeSimulatedSubjects(data.subjects, simulatedMap) : []
  );

  const simulatedTotalAdded = $derived(Object.keys(simulatedMap).length);

  async function handleLogin(username: string, password: string, remember: boolean) {
    error = null;
    const cachedOwner = loadSnapshotOwner();
    const cachedSnap = cachedOwner === username ? loadSnapshot() : null;

    if (cachedOwner && cachedOwner !== username) {
      clearSnapshot();
      cachedCalendars = {};
    }

    if (cachedSnap) {
      activeOwner = username;
      credentials = { username, password };
      if (remember) {
        savedCreds = { username, password };
        saveCredentials({ username, password });
      } else {
        savedCreds = null;
        clearCredentials();
      }

      data = cachedSnap;
      saveCachedCalendar(cachedSnap.calendar, username);
      cachedCalendars = loadCachedCalendars();
      selectedYear = cachedSnap.calendar.year;
      selectedMonth = cachedSnap.calendar.month;
      resetSimulation();

      // Refresh in background while the user immediately sees the cached view
      loading = true;
      const canQuick = cachedSnap.timetable.length > 0;
      try {
        const res = await syncAttendance({
          username,
          password,
          semester: cachedSnap.current_semester,
          session_token: cachedSnap.session_token ?? undefined,
          quick: canQuick
        });
        let merged = res;
        if (canQuick && res.timetable.length === 0) {
          const prevMetaByCode = new Map(
            cachedSnap.subjects.map((s, idx) => [s.code, { s, idx }])
          );
          const mergedSubjects = res.subjects.map((s) => {
            const old = prevMetaByCode.get(s.code)?.s;
            return old
              ? { ...s, name: old.name, subject_type: old.subject_type, teacher: old.teacher }
              : s;
          });
          mergedSubjects.sort((a, b) => {
            const ia = prevMetaByCode.get(a.code)?.idx ?? Number.MAX_SAFE_INTEGER;
            const ib = prevMetaByCode.get(b.code)?.idx ?? Number.MAX_SAFE_INTEGER;
            return ia - ib;
          });
          merged = {
            ...res,
            subjects: mergedSubjects,
            timetable: cachedSnap.timetable
          };
        }
        data = merged;
        saveSnapshot(merged, username);
        saveCachedCalendar(merged.calendar, username);
        cachedCalendars = loadCachedCalendars();
        selectedYear = merged.calendar.year;
        selectedMonth = merged.calendar.month;
      } catch (err) {
        if (err instanceof ApiError && err.status === 401) {
          clearCredentials();
          clearSnapshot();
          savedCreds = null;
          credentials = null;
          activeOwner = null;
          cachedCalendars = {};
          data = null;
          error = err.message;
        } else {
          error = err instanceof Error ? err.message : "Background refresh failed";
        }
      } finally {
        loading = false;
      }
      return;
    }

    const currentAttempt = ++loginAttemptId;
    loading = true;
    pendingUsername = username;
    showLoadingShell = false;
    const shellTimer = setTimeout(() => {
      if (loginAttemptId === currentAttempt && loading && !data) {
        showLoadingShell = true;
      }
    }, 2500);

    try {
      const res = await syncAttendance({ username, password });
      if (loginAttemptId !== currentAttempt) return;
      activeOwner = username;
      credentials = { username, password };
      if (remember) {
        savedCreds = { username, password };
        saveCredentials({ username, password });
      } else {
        savedCreds = null;
        clearCredentials();
      }
      data = res;
      saveSnapshot(res, username);
      saveCachedCalendar(res.calendar, username);
      cachedCalendars = loadCachedCalendars();
      selectedYear = res.calendar.year;
      selectedMonth = res.calendar.month;
      resetSimulation();
    } catch (err) {
      if (loginAttemptId !== currentAttempt) return;
      error = err instanceof Error ? err.message : "Failed to sign in";
    } finally {
      clearTimeout(shellTimer);
      if (loginAttemptId === currentAttempt) {
        loading = false;
        showLoadingShell = false;
        pendingUsername = null;
      }
    }
  }

  async function handleSync(semester?: string) {
    if (!credentials) {
      clearSnapshot();
      cachedCalendars = {};
      activeOwner = null;
      data = null;
      return;
    }
    const prev = data;
    const canQuickSync = Boolean(
      prev &&
        prev.timetable.length > 0 &&
        (!semester || semester === prev.current_semester)
    );

    loading = true;
    error = null;
    try {
      const res = await syncAttendance({
        username: credentials.username,
        password: credentials.password,
        semester,
        session_token: prev?.session_token ?? undefined,
        quick: canQuickSync
      });

      let merged = res;
      if (canQuickSync && prev && res.timetable.length === 0) {
        const prevMetaByCode = new Map(prev.subjects.map((s, idx) => [s.code, { s, idx }]));
        const mergedSubjects = res.subjects.map((s) => {
          const old = prevMetaByCode.get(s.code)?.s;
          return old
            ? { ...s, name: old.name, subject_type: old.subject_type, teacher: old.teacher }
            : s;
        });
        mergedSubjects.sort((a, b) => {
          const ia = prevMetaByCode.get(a.code)?.idx ?? Number.MAX_SAFE_INTEGER;
          const ib = prevMetaByCode.get(b.code)?.idx ?? Number.MAX_SAFE_INTEGER;
          return ia - ib;
        });
        merged = {
          ...res,
          subjects: mergedSubjects,
          timetable: prev.timetable
        };
      }

      activeOwner = credentials.username;
      data = merged;
      saveSnapshot(merged, credentials.username);
      saveCachedCalendar(merged.calendar, credentials.username);
      cachedCalendars = loadCachedCalendars();
      selectedYear = merged.calendar.year;
      selectedMonth = merged.calendar.month;
      resetSimulation();
    } catch (err) {
      error = err instanceof Error ? err.message : "Sync failed";
    } finally {
      loading = false;
    }
  }

  async function handleChangeMonthYear(year: number, month: number) {
    selectedYear = year;
    selectedMonth = month;
    if (!data || !credentials) return;

    const owner = credentials.username;
    const key = monthKey(data.current_semester, year, month, owner);
    if (cachedCalendars[key]) return;

    const inEtlabMonths = data.available_months.some((m) => Number(m.value) === month);
    const inEtlabYears = data.available_years.some((y) => Number(y.value) === year);
    if (!inEtlabMonths || !inEtlabYears) return;

    loadingMonth = true;
    try {
      const grid = await fetchCalendarMonth({
        username: credentials.username,
        password: credentials.password,
        semester: data.current_semester,
        month: String(month),
        year: String(year),
        session_token: data.session_token ?? undefined
      });
      saveCachedCalendar(grid, owner);
      cachedCalendars = loadCachedCalendars();
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) {
        error = err.message;
      }
      // Fall back to timetable prediction if Etlab doesn't serve that month
    } finally {
      loadingMonth = false;
    }
  }

  function resetSimulation() {
    simulateMode = false;
    simulatedMap = {};
    saturdayOverrides = {};
  }

  function handleToggleSimulate() {
    if (simulateMode) {
      resetSimulation();
    } else {
      simulateMode = true;
    }
  }

  function handleSetSimulatedCells(
    updates: Array<{ key: string; code: string | null; name: string | null; active: boolean }>
  ) {
    const next = { ...simulatedMap };
    for (const u of updates) {
      if (u.active) {
        next[u.key] = { code: u.code, name: u.name };
      } else {
        delete next[u.key];
      }
    }
    simulatedMap = next;
  }

  async function handleApplyWeekdayFullDay(
    dateStr: string,
    weekday: WeekdayName,
    isSaturday: boolean
  ) {
    if (!data) return;
    const [y, m, d] = dateStr.split("-").map(Number);
    if (d < 1 || d > daysInMonth(y, m)) return;

    await handleChangeMonthYear(y, m);

    if (isSaturday) {
      saturdayOverrides = { ...saturdayOverrides, [dateStr]: weekday };
    }

    const ttDay = data.timetable.find((t) => t.day.toLowerCase() === weekday.toLowerCase());
    if (!ttDay) return;

    const grid = activeCalendarGrid;
    const etlabDay = grid?.days.find((gd) => gd.day === d);
    const next = { ...simulatedMap };

    for (const slot of ttDay.slots) {
      if (slot.kind === "Free") continue;
      const etlabCell = etlabDay?.cells.find((c) => c.period === slot.period);
      const alreadyMarked =
        etlabCell !== undefined &&
        etlabCell.status !== "Empty" &&
        etlabCell.status !== "Holiday";
      if (alreadyMarked) continue;

      const key = `${formatDateStr(y, m, d)}:${slot.period}`;
      next[key] = { code: slot.subject_code, name: slot.subject_name };
    }

    simulatedMap = next;
  }

  function handleLogout() {
    clearCredentials();
    savedCreds = null;
    credentials = null;
    data = null;
    error = null;
    resetSimulation();
  }
  function handleCancelPendingLogin() {
    loginAttemptId++;
    loading = false;
    showLoadingShell = false;
    pendingUsername = null;
    error = null;
  }
</script>

{#if !data && showLoadingShell && pendingUsername}
  <LoadingSkeleton username={pendingUsername} onCancel={handleCancelPendingLogin} />
{:else if !data}
  <LoginScreen
    initialUsername={savedCreds?.username ?? ""}
    initialPassword={savedCreds?.password ?? ""}
    initialRemember={Boolean(savedCreds)}
    {loading}
    {error}
    onSubmit={handleLogin}
  />
{:else}
  <div class="min-h-screen bg-[#f8f8f7]">
    <TopBar
      studentName={data.student_name}
      semesters={data.semesters}
      currentSemester={data.current_semester}
      syncing={loading}
      onSelectSemester={(sem) => handleSync(sem)}
      onSync={() => handleSync(data?.current_semester)}
      onLogout={handleLogout}
    />

    <main class="mx-auto max-w-7xl px-4 sm:px-6 py-6 space-y-8">
      {#if error}
        <div
          role="alert"
          class="rounded-lg border border-[#fecaca] bg-[#fef2f2] px-4 py-2.5 text-sm text-[#991b1b]"
        >
          {error}
        </div>
      {/if}

      <SubjectSummary
        subjects={simulatedSubjects}
        overallAttended={data.overall_attended}
        overallTotal={data.overall_total}
        dutyLeaveCount={data.duty_leave_count}
        {simulatedTotalAdded}
        {simulateMode}
      />

      <AttendanceCalendar
        {selectedYear}
        {selectedMonth}
        availableMonths={data.available_months}
        availableYears={data.available_years}
        calendarGrid={activeCalendarGrid}
        timetable={data.timetable}
        subjects={data.subjects}
        {loadingMonth}
        {simulateMode}
        {simulatedMap}
        {saturdayOverrides}
        onChangeMonthYear={handleChangeMonthYear}
        onToggleSimulate={handleToggleSimulate}
        onSetSimulatedCells={handleSetSimulatedCells}
        onApplyWeekdayFullDay={handleApplyWeekdayFullDay}
      />
    </main>
  </div>
{/if}
