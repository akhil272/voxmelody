import { isTauri } from "@tauri-apps/api/core";
import { isActiveJob, isDoneJob, mergeJob, moveBefore, trimJobs } from "#lib/utils.js";
import * as api from "./api.js";
import type { Job, JobLane } from "./types.js";

const HISTORY = 10;

class JobsStore {
  jobs = $state<Job[]>([]);
  /** Waiting jobs are held; the running one finishes. */
  paused = $state(false);
  #waiters = new Map<number, ((job: Job) => void)[]>();
  #offered = false;

  /** Samples are heard once and never listed. */
  listed = $derived(this.jobs.filter(({ kind }) => kind !== "preview"));
  running = $derived(this.listed.filter(({ state }) => state === "running"));
  waiting = $derived(this.listed.filter(({ state }) => state === "waiting"));
  active = $derived(this.listed.filter(isActiveJob));
  finished = $derived(this.listed.filter(isDoneJob).reverse().slice(0, HISTORY));
  stopped = $derived(this.listed.filter(({ state }) => state === "stopped"));

  async init() {
    if (!isTauri()) return;
    await api.onJobChanged((job) => this.#update(job));
    await this.refresh();
    this.paused = await api.queuePaused();
  }

  async refresh() {
    const jobs = await api.listJobs();
    this.jobs = jobs;
    for (const job of jobs) this.#settle(job);
  }

  find(id: number | null) {
    return this.jobs.find((job) => job.id === id) ?? null;
  }

  /** True the first time it is asked, so stopped renders are offered once. */
  offerStopped() {
    if (this.#offered) return false;
    this.#offered = true;
    return true;
  }

  /** Jobs waiting in a lane. */
  waitingIn(lane: JobLane) {
    return this.waiting.filter((job) => job.lane === lane).length;
  }

  /** Resolves once the job has ended, however it ended. */
  waitFor(id: number) {
    const job = this.find(id);
    if (job && !isActiveJob(job)) return Promise.resolve(job);
    return new Promise<Job>((resolve) => {
      this.#waiters.set(id, [...(this.#waiters.get(id) ?? []), resolve]);
    });
  }

  async cancel(id: number) {
    await api.cancelJob(id);
  }

  async retry(id: number) {
    await api.retryJob(id);
    await this.refresh();
  }

  async resume() {
    await api.resumeJobs();
    await this.refresh();
  }

  async setPaused(paused: boolean) {
    await api.pauseQueue(paused);
    this.paused = paused;
  }

  /** Moves a waiting job to `to` among the waiting jobs. */
  async move(id: number, to: number) {
    const ids = this.waiting.map((job) => job.id);
    if (to < 0 || to >= ids.length) return;
    await api.moveJob(id, moveBefore(ids, id, to));
    await this.refresh();
  }

  async discard() {
    await api.discardJobs();
    await this.refresh();
  }

  #update(job: Job) {
    this.jobs = mergeJob(this.jobs, job);
    this.#settle(job);
    // Waiters are answered first, so a job can be dropped once it is done.
    if (!isActiveJob(job)) this.jobs = trimJobs(this.jobs, HISTORY);
  }

  #settle(job: Job) {
    if (isActiveJob(job)) return;
    const waiters = this.#waiters.get(job.id);
    this.#waiters.delete(job.id);
    for (const resolve of waiters ?? []) resolve(job);
  }
}

export const jobs = new JobsStore();
