<script lang="ts">
  import {
    buildDisplayMonth,
    getWeekdayName,
    MONTH_NAMES,
    ordinalDay,
    shortSubjectLabel,
    WEEKDAYS,
    type DisplayCell,
    type WeekdayName
  } from "../lib/simulator";
  import type { CalendarGrid, SelectOption, SubjectAttendance, TimetableDay } from "../lib/types";

  interface Props {
    selectedYear: number;
    selectedMonth: number;
    availableMonths: SelectOption[];
    availableYears: SelectOption[];
    calendarGrid: CalendarGrid | null;
    timetable: TimetableDay[];
    subjects: SubjectAttendance[];
    loadingMonth: boolean;
    simulateMode: boolean;
    simulatedMap: Record<string, { code: string | null; name: string | null }>;
    saturdayOverrides: Record<string, WeekdayName>;
    onChangeMonthYear: (year: number, month: number) => void;
    onToggleSimulate: () => void;
    onSetSimulatedCells: (
      updates: Array<{ key: string; code: string | null; name: string | null; active: boolean }>
    ) => void;
    onApplyWeekdayFullDay: (dateStr: string, weekday: WeekdayName, isSaturday: boolean) => void;
  }

  let {
    selectedYear,
    selectedMonth,
    availableMonths,
    availableYears,
    calendarGrid,
    timetable,
    subjects,
    loadingMonth,
    simulateMode,
    simulatedMap,
    saturdayOverrides,
    onChangeMonthYear,
    onToggleSimulate,
    onSetSimulatedCells,
    onApplyWeekdayFullDay
  }: Props = $props();

  let pickedDate = $state("");
  let dateNotice = $state<{ kind: "error" | "saturday"; message: string; dateStr?: string } | null>(
    null
  );
  let saturdayWeekday = $state<WeekdayName>("Monday");

  // Pointer drag state for hold-and-slide simulation
  let dragging = $state(false);
  let dragTargetActive = $state(true);
  let visitedDuringDrag = new Set<string>();

  const periodHeaders = $derived.by(() => {
    if (calendarGrid && calendarGrid.periods.length === 7) {
      return calendarGrid.periods;
    }
    const mon = timetable[0];
    if (mon && mon.slots.length === 7) {
      return mon.slots.map((s) => `P${s.period} (${s.time_range})`);
    }
    return ["P1", "P2", "P3", "P4", "P5", "P6", "P7"];
  });

  function compactPeriodLabel(idx: number): string {
    const raw = periodHeaders[idx] ?? `P${idx + 1}`;
    const m = raw.match(/^(P\d+)\s*\(([^)]+)\)/);
    if (!m) return raw;
    // "09:00 AM-09:55 AM" -> "P1 · 9:00"
    const start = m[2].split("-")[0]?.trim().replace(/\s*(AM|PM)$/i, "").replace(/^0/, "") ?? "";
    return start ? `${m[1]} · ${start}` : m[1];
  }

  const yearOptions = $derived.by(() => {
    const set = new Set<number>([selectedYear, new Date().getFullYear()]);
    for (const y of availableYears) {
      const n = Number(y.value);
      if (!Number.isNaN(n)) set.add(n);
    }
    return Array.from(set).sort((a, b) => a - b);
  });

  const monthOptions = $derived.by(() => {
    const etlabSet = new Set(availableMonths.map((m) => Number(m.value)));
    return MONTH_NAMES.map((label, idx) => {
      const val = idx + 1;
      return {
        value: val,
        label: etlabSet.has(val) ? label : `${label} (Predicted)`
      };
    });
  });

  const displayRows = $derived(
    buildDisplayMonth(
      selectedYear,
      selectedMonth,
      calendarGrid,
      timetable,
      simulatedMap,
      saturdayOverrides,
      subjects
    )
  );

  const simulatedCount = $derived(Object.keys(simulatedMap).length);

  function cellClasses(cell: DisplayCell): string {
    if (cell.isSimulatedAbsent) {
      return "bg-[#dc2626] text-white border-[#b91c1c] font-medium";
    }
    if (cell.isPredicted) {
      return simulateMode
        ? "bg-[#f4f4f5] text-[#52525b] border-dashed border-[#a1a1aa] hover:border-[#dc2626] hover:bg-[#fef2f2] hover:text-[#991b1b]"
        : "bg-[#f4f4f5] text-[#71717a] border-dashed border-[#d4d4d8]";
    }
    switch (cell.status) {
      case "Present":
        return "bg-[#ecfdf5] text-[#065f46] border-[#a7f3d0]";
      case "Absent":
        return "bg-[#fef2f2] text-[#991b1b] border-[#fecaca]";
      case "DutyLeave":
        return "bg-[#f5f3ff] text-[#5b21b6] border-[#ddd6fe]";
      case "Leave":
        return "bg-[#fefce8] text-[#854d0e] border-[#fef08a]";
      case "OnDuty":
        return "bg-[#fdf2f8] text-[#9d174d] border-[#fbcfe8]";
      case "Suspension":
        return "bg-[#fff7ed] text-[#9a3412] border-[#fed7aa]";
      case "Special":
        return "bg-[#fef2f2] text-[#991b1b] border-[#fecaca]";
      default:
        return "bg-white text-[#a1a1aa] border-[#e4e4e7]";
    }
  }

  function handleCellPointerDown(cell: DisplayCell, e: PointerEvent) {
    if (!simulateMode || !cell.isInteractive) return;
    e.preventDefault();
    dragging = true;
    dragTargetActive = !cell.isSimulatedAbsent;
    visitedDuringDrag = new Set([cell.key]);
    onSetSimulatedCells([
      {
        key: cell.key,
        code: cell.subjectCode,
        name: cell.subjectName,
        active: dragTargetActive
      }
    ]);
  }

  function handleGridPointerMove(e: PointerEvent) {
    if (!dragging || !simulateMode) return;
    const el = document.elementFromPoint(e.clientX, e.clientY);
    const btn = el?.closest<HTMLElement>("[data-sim-key]");
    if (!btn) return;
    const key = btn.dataset.simKey;
    if (!key || visitedDuringDrag.has(key)) return;
    visitedDuringDrag.add(key);

    onSetSimulatedCells([
      {
        key,
        code: btn.dataset.simCode || null,
        name: btn.dataset.simName || null,
        active: dragTargetActive
      }
    ]);
  }

  function stopDragging() {
    if (dragging) {
      dragging = false;
      visitedDuringDrag.clear();
    }
  }

  function toggleWholeRow(dayNum: number) {
    if (!simulateMode) return;
    const row = displayRows.find((r) => r.day === dayNum);
    if (!row) return;
    const interactive = row.cells.filter((c) => c.isInteractive);
    if (interactive.length === 0) return;
    const allMarked = interactive.every((c) => c.isSimulatedAbsent);
    onSetSimulatedCells(
      interactive.map((c) => ({
        key: c.key,
        code: c.subjectCode,
        name: c.subjectName,
        active: !allMarked
      }))
    );
  }

  function handleApplyPickedDate() {
    dateNotice = null;
    if (!pickedDate) return;
    const parts = pickedDate.split("-").map(Number);
    if (parts.length !== 3 || parts.some(Number.isNaN)) return;
    const [y, m, d] = parts;
    const weekday = getWeekdayName(y, m, d);

    if (weekday === "Sunday") {
      dateNotice = {
        kind: "error",
        message: `Invalid selection: ${pickedDate} is a Sunday (no classes).`
      };
      return;
    }

    if (weekday === "Saturday") {
      dateNotice = {
        kind: "saturday",
        message: `${pickedDate} is a Saturday. If it is a working day, pick which weekday's timetable applies:`,
        dateStr: pickedDate
      };
      return;
    }

    onApplyWeekdayFullDay(pickedDate, weekday as WeekdayName, false);
  }

  function handleConfirmSaturday() {
    if (!dateNotice?.dateStr) return;
    onApplyWeekdayFullDay(dateNotice.dateStr, saturdayWeekday, true);
    dateNotice = null;
  }
</script>

<svelte:window onpointermove={handleGridPointerMove} onpointerup={stopDragging} onpointercancel={stopDragging} />

<section aria-labelledby="calendar-heading" class="space-y-3 sm:space-y-4">
  <!-- Toolbar -->
  <div class="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
    <div>
      <h2 id="calendar-heading" class="text-lg font-semibold tracking-[-0.015em] text-[#18181b]">
        Attendance Calendar
      </h2>
      <p class="text-xs text-[#71717a] mt-0.5">
        {simulateMode
          ? "Tap or hold and slide across greyed-out slots to simulate absences."
          : "Recorded Etlab markings with weekday timetable fill on unmarked slots."}
      </p>
    </div>

    <div class="flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center">
      <!-- Month, Year & Simulate button row -->
      <div class="flex items-center gap-2">
        <select
          aria-label="Month"
          value={selectedMonth}
          disabled={loadingMonth}
          onchange={(e) => onChangeMonthYear(selectedYear, Number((e.currentTarget as HTMLSelectElement).value))}
          class="min-w-0 flex-1 sm:flex-none rounded-lg border border-[#e4e4e7] bg-white px-2.5 py-2 sm:py-1.5 text-sm font-medium text-[#18181b] focus:border-[#2563eb] focus:outline-none"
        >
          {#each monthOptions as opt (opt.value)}
            <option value={opt.value}>{opt.label}</option>
          {/each}
        </select>

        <select
          aria-label="Year"
          value={selectedYear}
          disabled={loadingMonth}
          onchange={(e) => onChangeMonthYear(Number((e.currentTarget as HTMLSelectElement).value), selectedMonth)}
          class="rounded-lg border border-[#e4e4e7] bg-white px-2.5 py-2 sm:py-1.5 text-sm font-medium text-[#18181b] tabular-nums focus:border-[#2563eb] focus:outline-none"
        >
          {#each yearOptions as yr (yr)}
            <option value={yr}>{yr}</option>
          {/each}
        </select>

        <button
          type="button"
          onclick={() => {
            dateNotice = null;
            onToggleSimulate();
          }}
          class="shrink-0 inline-flex items-center justify-center rounded-lg px-3.5 py-2 sm:py-1.5 text-sm font-medium transition-colors duration-150 {simulateMode
            ? 'bg-[#18181b] text-white hover:bg-[#27272a]'
            : 'bg-[#2563eb] text-white hover:bg-[#1d4ed8]'}"
        >
          {#if simulateMode}
            Reset{simulatedCount > 0 ? ` (${simulatedCount})` : ""}
          {:else}
            Simulate
          {/if}
        </button>
      </div>

      {#if simulateMode}
        <!-- Inline Date Picker for full-day simulation -->
        <div class="flex items-center justify-between gap-2 rounded-lg border border-[#e4e4e7] bg-white px-2.5 py-1.5 sm:py-1">
          <input
            aria-label="Simulate full day by date"
            type="date"
            bind:value={pickedDate}
            class="min-w-0 flex-1 bg-transparent text-xs font-medium text-[#18181b] focus:outline-none tabular-nums"
          />
          <button
            type="button"
            onclick={handleApplyPickedDate}
            disabled={!pickedDate}
            class="shrink-0 rounded-md bg-[#f1f1ee] px-2.5 py-1 text-xs font-medium text-[#18181b] hover:bg-[#e4e4e7] disabled:opacity-40"
          >
            Apply Day
          </button>
        </div>
      {/if}
    </div>
  </div>

  <!-- Inline Date Picker Notices (Saturday / Sunday) -->
  {#if simulateMode && dateNotice}
    {#if dateNotice.kind === "error"}
      <div
        role="alert"
        class="flex items-center justify-between gap-3 rounded-lg border border-[#fecaca] bg-[#fef2f2] px-3.5 py-2.5 text-sm text-[#991b1b]"
      >
        <span>{dateNotice.message}</span>
        <button
          type="button"
          onclick={() => (dateNotice = null)}
          class="shrink-0 text-xs font-medium underline"
        >
          Dismiss
        </button>
      </div>
    {:else if dateNotice.kind === "saturday"}
      <div
        role="status"
        class="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between rounded-lg border border-[#fde68a] bg-[#fefce8] px-3.5 py-2.5 text-sm text-[#854d0e]"
      >
        <span>{dateNotice.message}</span>
        <div class="flex items-center gap-2 shrink-0">
          <select
            aria-label="Weekday timetable for Saturday"
            bind:value={saturdayWeekday}
            class="rounded-md border border-[#fcd34d] bg-white px-2 py-1 text-xs font-medium text-[#18181b]"
          >
            {#each WEEKDAYS as wd (wd)}
              <option value={wd}>{wd}</option>
            {/each}
          </select>
          <button
            type="button"
            onclick={handleConfirmSaturday}
            class="rounded-md bg-[#854d0e] px-2.5 py-1 text-xs font-medium text-white hover:bg-[#713f12]"
          >
            Apply
          </button>
          <button
            type="button"
            onclick={() => (dateNotice = null)}
            class="text-xs font-medium underline"
          >
            Cancel
          </button>
        </div>
      </div>
    {/if}
  {/if}

  <!-- Legend -->
  <div class="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-xs text-[#52525b]">
    <div class="flex items-center gap-1.5">
      <span class="h-3 w-3 rounded-sm border border-[#a7f3d0] bg-[#ecfdf5]"></span>
      <span>Present</span>
    </div>
    <div class="flex items-center gap-1.5">
      <span class="h-3 w-3 rounded-sm border border-[#fecaca] bg-[#fef2f2]"></span>
      <span>Absent</span>
    </div>
    <div class="flex items-center gap-1.5">
      <span class="h-3 w-3 rounded-sm border border-[#ddd6fe] bg-[#f5f3ff]"></span>
      <span>Duty Leave</span>
    </div>
    <div class="flex items-center gap-1.5">
      <span class="h-3 w-3 rounded-sm border border-dashed border-[#d4d4d8] bg-[#f4f4f5]"></span>
      <span>Predicted</span>
    </div>
    {#if simulateMode}
      <div class="flex items-center gap-1.5">
        <span class="h-3 w-3 rounded-sm border border-[#b91c1c] bg-[#dc2626]"></span>
        <span class="font-medium text-[#18181b]">Simulated Absent</span>
      </div>
    {/if}
  </div>

  <!-- Mobile Day-by-Day Stack (< md): zero horizontal scroll, full subject readability, touch slide works cleanly -->
  <div class="md:hidden overflow-hidden rounded-xl border border-[#e4e4e7] bg-white divide-y divide-[#e4e4e7] {simulateMode ? 'select-none' : ''}">
    {#if loadingMonth}
      <div class="bg-[#f8f8f7] px-3.5 py-2 text-xs text-[#52525b]">
        Loading {MONTH_NAMES[selectedMonth - 1]} {selectedYear} from Etlab…
      </div>
    {/if}

    {#each displayRows as row (row.dateStr)}
      {#if row.isHoliday || row.isWeekendBlank}
        <div class="flex items-center justify-between bg-[#fafaf9] px-3.5 py-2 text-xs text-[#a1a1aa] tabular-nums">
          <span class="font-medium {row.isSunday ? 'text-[#dc2626]/60' : ''}">
            {ordinalDay(row.day)} {row.weekday.slice(0, 3)}
          </span>
          <span>{row.isHoliday ? "Holiday" : "Off"}</span>
        </div>
      {:else}
        <div class="px-3 py-2.5 space-y-2">
          <div class="flex items-center justify-between">
            <div class="flex items-baseline gap-1.5 tabular-nums">
              <span class="text-sm font-semibold text-[#18181b]">{ordinalDay(row.day)}</span>
              <span class="text-xs text-[#71717a]">{row.weekday}</span>
            </div>
            {#if simulateMode && row.cells.some((c) => c.isInteractive)}
              {@const interactive = row.cells.filter((c) => c.isInteractive)}
              {@const allMarked = interactive.every((c) => c.isSimulatedAbsent)}
              <button
                type="button"
                onclick={() => toggleWholeRow(row.day)}
                class="rounded-md border border-[#e4e4e7] bg-[#f8f8f7] px-2 py-1 text-[11px] font-medium text-[#52525b] active:bg-[#e4e4e7]"
              >
                {allMarked ? "Clear day" : "Mark day absent"}
              </button>
            {/if}
          </div>

          <div class="grid grid-cols-2 gap-1.5">
            {#each row.cells as cell, idx (cell.key)}
              {#if cell.isInteractive}
                <button
                  type="button"
                  data-sim-key={cell.key}
                  data-sim-code={cell.subjectCode ?? ""}
                  data-sim-name={cell.subjectName ?? ""}
                  disabled={!simulateMode}
                  onpointerdown={(e) => handleCellPointerDown(cell, e)}
                  style={simulateMode ? "touch-action: none;" : undefined}
                  class="flex flex-col items-start justify-between rounded-md border px-2.5 py-2 text-left transition-colors duration-100 min-h-[54px] {cellClasses(cell)}"
                >
                  <span class="text-[10px] font-medium opacity-75 tabular-nums">
                    {compactPeriodLabel(idx)}
                  </span>
                  <span class="mt-0.5 text-xs leading-snug line-clamp-2 w-full">
                    {cell.subjectName ?? cell.subjectCode ?? ""}
                  </span>
                </button>
              {:else if cell.status !== "Empty"}
                <div
                  class="flex flex-col items-start justify-between rounded-md border px-2.5 py-2 text-left min-h-[54px] {cellClasses(cell)}"
                >
                  <span class="text-[10px] font-medium opacity-75 tabular-nums">
                    {compactPeriodLabel(idx)}
                  </span>
                  <span class="mt-0.5 text-xs leading-snug line-clamp-2 w-full">
                    {cell.subjectName ?? cell.subjectCode ?? cell.rawText}
                  </span>
                </div>
              {:else}
                <div class="flex flex-col items-start justify-between rounded-md border border-[#f1f1ee] bg-[#fafaf9] px-2.5 py-2 text-left min-h-[54px]">
                  <span class="text-[10px] font-medium text-[#a1a1aa] tabular-nums">
                    {compactPeriodLabel(idx)}
                  </span>
                  <span class="mt-0.5 text-[11px] text-[#a1a1aa]">Free</span>
                </div>
              {/if}
            {/each}
          </div>
        </div>
      {/if}
    {/each}
  </div>

  <!-- Desktop Grid (>= md) -->
  <div
    class="hidden md:block relative overflow-hidden rounded-xl border border-[#e4e4e7] bg-white {simulateMode
      ? 'select-none'
      : ''}"
  >
    {#if loadingMonth}
      <div class="border-b border-[#e4e4e7] bg-[#f8f8f7] px-4 py-2 text-xs text-[#52525b]">
        Loading {MONTH_NAMES[selectedMonth - 1]} {selectedYear} from Etlab…
      </div>
    {/if}

    <div class="overflow-x-auto">
      <table class="w-full min-w-[780px] border-collapse text-left text-xs">
        <thead>
          <tr class="border-b border-[#e4e4e7] bg-[#f1f1ee] text-[#52525b]">
            <th class="sticky left-0 z-10 w-24 border-r border-[#e4e4e7] bg-[#f1f1ee] px-3 py-2 font-medium">
              Date
            </th>
            {#each periodHeaders as ph (ph)}
              <th class="px-2 py-2 font-medium whitespace-nowrap">{ph}</th>
            {/each}
          </tr>
        </thead>
        <tbody class="divide-y divide-[#e4e4e7]">
          {#each displayRows as row (row.dateStr)}
            <tr class={row.isWeekendBlank || row.isHoliday ? "bg-[#fafaf9]" : ""}>
              <!-- Date Column -->
              <td
                class="sticky left-0 z-10 border-r border-[#e4e4e7] px-3 py-2 align-middle tabular-nums {row.isWeekendBlank || row.isHoliday
                  ? 'bg-[#fafaf9] text-[#a1a1aa]'
                  : 'bg-white text-[#18181b]'}"
              >
                {#if simulateMode && !row.isWeekendBlank && !row.isHoliday && row.cells.some((c) => c.isInteractive)}
                  <button
                    type="button"
                    onclick={() => toggleWholeRow(row.day)}
                    title="Toggle all predicted periods for this day"
                    class="flex w-full items-center justify-between text-left hover:text-[#2563eb]"
                  >
                    <span class="font-medium">{ordinalDay(row.day)}</span>
                    <span class="text-[11px] text-[#71717a]">{row.weekday.slice(0, 3)}</span>
                  </button>
                {:else}
                  <div class="flex items-center justify-between">
                    <span class="font-medium {row.isSunday ? 'text-[#dc2626]/70' : ''}">
                      {ordinalDay(row.day)}
                    </span>
                    <span class="text-[11px] text-[#71717a]">{row.weekday.slice(0, 3)}</span>
                  </div>
                {/if}
              </td>

              {#if row.isHoliday}
                <td colspan="7" class="px-3 py-2 text-center text-[11px] text-[#a1a1aa]">
                  Holiday
                </td>
              {:else if row.isWeekendBlank}
                <td colspan="7" class="px-3 py-1.5"></td>
              {:else}
                {#each row.cells as cell (cell.key)}
                  <td class="p-1 align-stretch">
                    {#if cell.isInteractive}
                      <button
                        type="button"
                        data-sim-key={cell.key}
                        data-sim-code={cell.subjectCode ?? ""}
                        data-sim-name={cell.subjectName ?? ""}
                        disabled={!simulateMode}
                        onpointerdown={(e) => handleCellPointerDown(cell, e)}
                        title={cell.subjectName ?? cell.rawText}
                        style={simulateMode ? "touch-action: none;" : undefined}
                        class="flex min-h-12 w-full items-center justify-center rounded border px-1.5 py-1 text-center text-[11px] leading-tight transition-colors duration-100 {cellClasses(cell)} {!simulateMode
                          ? 'cursor-default'
                          : ''}"
                      >
                        <span class="line-clamp-3">
                          {shortSubjectLabel(cell.subjectCode, cell.subjectName)}
                        </span>
                      </button>
                    {:else if cell.status !== "Empty"}
                      <div
                        title={cell.subjectName ?? cell.rawText}
                        class="flex min-h-12 w-full items-center justify-center rounded border px-1.5 py-1 text-center text-[11px] leading-tight {cellClasses(cell)}"
                      >
                        <span class="line-clamp-3">
                          {shortSubjectLabel(cell.subjectCode, cell.subjectName)}
                        </span>
                      </div>
                    {:else}
                      <div class="h-12 w-full rounded border border-[#f1f1ee] bg-[#fafaf9]"></div>
                    {/if}
                  </td>
                {/each}
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
</section>
