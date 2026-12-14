/** Mesas en las que el mozo dejó abierto el pedido desde el QR. */
export function liveMesaTables(metadata) {
  const raw = metadata?.mesa_qr_live_tables;
  if (!Array.isArray(raw)) return [];
  return [
    ...new Set(
      raw
        .map((entry) => Number(entry))
        .filter((entry) => Number.isFinite(entry) && entry >= 1)
    )
  ].sort((a, b) => a - b);
}

export async function setMesaQrLive(supabase, restaurantId, tableNumber, live) {
  const table = Number(tableNumber);
  const id = String(restaurantId || "").trim();
  if (!id || !Number.isFinite(table) || table < 1) {
    return { error: { message: "Mesa inválida" }, metadata: null };
  }
  const { data, error } = await supabase
    .from("restaurants")
    .select("metadata")
    .eq("id", id)
    .maybeSingle();
  if (error) return { error, metadata: null };
  const metadata =
    data?.metadata && typeof data.metadata === "object" && !Array.isArray(data.metadata)
      ? { ...data.metadata }
      : {};
  const tables = new Set(liveMesaTables(metadata));
  if (live) tables.add(table);
  else tables.delete(table);
  metadata.mesa_qr_live_tables = [...tables];
  const updated = await supabase.from("restaurants").update({ metadata }).eq("id", id);
  if (updated.error) return { error: updated.error, metadata: null };
  return { error: null, metadata };
}

/** El mozo o el encargado piden la cuenta. La PC de cocina la imprime en la otra impresora. */
export async function requestBillPrint(supabase, restaurantId, { tableNumber, orderIds, requestedBy }) {
  const id = String(restaurantId || "").trim();
  const ids = [...new Set((orderIds || []).map((value) => String(value || "").trim()).filter(Boolean))];
  if (!id || !ids.length) {
    return { error: { message: "No hay pedidos para imprimir" } };
  }
  const { data, error } = await supabase
    .from("restaurants")
    .select("metadata")
    .eq("id", id)
    .maybeSingle();
  if (error) return { error };
  const metadata =
    data?.metadata && typeof data.metadata === "object" && !Array.isArray(data.metadata)
      ? { ...data.metadata }
      : {};
  const jobs = Array.isArray(metadata.bill_print_jobs) ? metadata.bill_print_jobs : [];
  const job = {
    id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
    at: new Date().toISOString(),
    autoPaidAt: new Date(Date.now() + 2 * 60 * 1000).toISOString(),
    autoPaid: false,
    tableNumber: tableNumber == null ? "" : String(tableNumber),
    orderIds: ids,
    requestedBy: String(requestedBy || "").trim()
  };
  metadata.bill_print_jobs = [...jobs, job].slice(-30);
  const updated = await supabase.from("restaurants").update({ metadata }).eq("id", id);
  if (updated.error) return { error: updated.error };
  return { error: null, job };
}

/** Completa las cuentas cuyo plazo automático de dos minutos ya venció. */
export async function processDueBillPayments(supabase, restaurantId) {
  const { data, error } = await supabase
    .from("restaurants")
    .select("metadata")
    .eq("id", restaurantId)
    .maybeSingle();
  if (error || !data) return { error, updatedOrders: [], completedJobs: [] };

  const metadata = data.metadata && typeof data.metadata === "object" && !Array.isArray(data.metadata)
    ? data.metadata
    : {};
  const jobs = Array.isArray(metadata.bill_print_jobs) ? metadata.bill_print_jobs : [];
  const dueJobs = jobs.filter((job) =>
    job?.id && !job.autoPaid && Number.isFinite(Date.parse(job.autoPaidAt)) && Date.parse(job.autoPaidAt) <= Date.now()
  );
  const updatedOrders = [];
  const completedJobs = [];

  for (const job of dueJobs) {
    const ids = [...new Set((job.orderIds || []).map((id) => String(id || "").trim()).filter(Boolean))];
    if (ids.length) {
      const { data: updated, error: updateError } = await supabase
        .from("orders")
        .update({ payment_status: "paid", payment_paid_at: new Date().toISOString() })
        .eq("restaurant_id", restaurantId)
        .in("id", ids)
        .neq("status", "cancelled")
        .neq("payment_status", "paid")
        .select("*");
      if (updateError) continue;
      updatedOrders.push(...(updated || []));
    }
    completedJobs.push(job);
  }

  if (completedJobs.length) {
    const { data: latest } = await supabase
      .from("restaurants")
      .select("metadata")
      .eq("id", restaurantId)
      .maybeSingle();
    const latestMetadata = latest?.metadata && typeof latest.metadata === "object" && !Array.isArray(latest.metadata)
      ? { ...latest.metadata }
      : {};
    const latestJobs = Array.isArray(latestMetadata.bill_print_jobs) ? latestMetadata.bill_print_jobs : [];
    const completedIds = new Set(completedJobs.map((job) => job.id));
    latestMetadata.bill_print_jobs = latestJobs.map((job) => completedIds.has(job.id) ? { ...job, autoPaid: true } : job);
    const { error: saveError } = await supabase.from("restaurants").update({ metadata: latestMetadata }).eq("id", restaurantId);
    if (saveError) return { error: saveError, updatedOrders, completedJobs: [] };
  }

  return { error: null, updatedOrders, completedJobs };
}
