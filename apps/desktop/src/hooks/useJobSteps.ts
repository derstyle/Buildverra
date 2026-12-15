import { useState, useEffect, useCallback } from "react";
import { api } from "../api/commands";
import type { StepInfo, StepsResponse } from "../api/types";

interface UseJobStepsResult {
  steps: StepInfo[];
  stepsDiscovered: number;
  jobName: string | null;
  loading: boolean;
  expandedStep: number | null;
  stepLogs: Record<number, string[]>;
  toggleStep: (stepNumber: number) => void;
}

export function useJobSteps(runnerId: string | undefined, isBusy: boolean): UseJobStepsResult {
  const [stepsResponse, setStepsResponse] = useState<StepsResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [expandedStep, setExpandedStep] = useState<number | null>(null);

  // Only poll local Worker step metadata. GitHub's job log download is
  // not a reliable live stream and commonly returns HTTP 404 until completion.
  useEffect(() => {
    setStepsResponse(null);
    setExpandedStep(null);
    if (!isBusy || !runnerId) {
      setLoading(false);
      return;
    }
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    setLoading(true);
    const fetchSteps = async () => {
      try {
        const data = await api.getRunnerSteps(runnerId);
        if (!disposed) setStepsResponse(data);
      } catch {
        // Keep the last known local step metadata during a transient error.
      } finally {
        if (!disposed) {
          setLoading(false);
          timer = setTimeout(fetchSteps, 2000);
        }
      }
    };
    void fetchSteps();
    return () => {
      disposed = true;
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [isBusy, runnerId]);

  const toggleStep = useCallback((stepNumber: number) => {
    setExpandedStep((prev) => (prev === stepNumber ? null : stepNumber));
  }, []);

  return {
    steps: stepsResponse?.steps ?? [],
    stepsDiscovered: stepsResponse?.steps_discovered ?? 0,
    jobName: stepsResponse?.job_name ?? null,
    loading,
    expandedStep,
    stepLogs: {},
    toggleStep,
  };
}
