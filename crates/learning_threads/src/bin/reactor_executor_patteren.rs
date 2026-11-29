use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TaskState {
    Ready,
    Pending,
}

struct Task {
    id: usize,
    state: TaskState,
    poll_count: usize,
}

impl Task {
    fn new(id: usize) -> Self {
        Self {
            id,
            state: TaskState::Pending,
            poll_count: 0,
        }
    }

    // Polling advances the task's state machine
    fn poll(&mut self) -> TaskState {
        self.poll_count += 1;
        println!(
            "[Executor] Polling Task {} (Attempt {})",
            self.id, self.poll_count
        );

        // Simulate that on the second poll, the Reactor has successfully acquired the I/O data
        if self.poll_count >= 2 {
            println!(
                "[Executor] Task {} acquired data and completed successfully!",
                self.id
            );
            TaskState::Ready
        } else {
            println!(
                "[Executor] Task {} is blocked on I/O. Yielding execution...",
                self.id
            );
            TaskState::Pending
        }
    }
}

struct Executor {
    ready_queue: VecDeque<Task>,
    to_reactor: Sender<usize>,
}

struct Reactor {
    from_executor: Receiver<usize>,
    to_executor: Sender<Task>,
}

fn main() {
    // Channel 1: Executor hands blocked task IDs to the Reactor
    let (to_reactor, from_executor) = channel::<usize>();

    // Channel 2: Reactor hands ready tasks back to the Executor
    let (to_executor, from_executor_queue) = channel::<Task>();

    let mut executor = Executor {
        ready_queue: VecDeque::new(),
        to_reactor,
    };

    // Initialize the executor queue with two pending tasks
    executor.ready_queue.push_back(Task::new(1));
    executor.ready_queue.push_back(Task::new(2));

    // Spawn the Reactor thread to simulate background kernel event monitoring (e.g., epoll)
    thread::spawn(move || {
        let reactor = Reactor {
            from_executor,
            to_executor,
        };

        // The Reactor waits for notifications from the Executor
        while let Ok(task_id) = reactor.from_executor.recv() {
            println!(
                "[Reactor] Registered interest in Task {} with OS event registry",
                task_id
            );

            // Simulate waiting for a real OS event (e.g., waiting 50ms for a TCP packet)
            thread::sleep(Duration::from_millis(50));

            println!(
                "[Reactor] Event for Task {} is ready! Waking up task...",
                task_id
            );

            // Re-create the task state to simulate sending it back to the run queue
            let mut woke_task = Task::new(task_id);
            woke_task.poll_count = 1; // Retain past progress state
            let _ = reactor.to_executor.send(woke_task);
        }
    });

    println!("Starting Executor event loop...");

    loop {
        // First, check if the Reactor has woken up any tasks and placed them back in our box
        while let Ok(task) = from_executor_queue.try_recv() {
            println!(
                "[Executor] Received woke Task {} from Reactor. Re-queueing...",
                task.id
            );
            executor.ready_queue.push_back(task);
        }

        // If both the Executor and Reactor queues are empty, we shut down cleanly
        if executor.ready_queue.is_empty() {
            println!("[Executor] No active tasks left in the queue. Shutting down.");
            break;
        }

        // Run the next task in the queue
        if let Some(mut task) = executor.ready_queue.pop_front() {
            match task.poll() {
                TaskState::Ready => {
                    // The task is complete. We let it drop out of memory.
                }
                TaskState::Pending => {
                    // Task is blocked on I/O. We register it with the Reactor and continue.
                    let _ = executor.to_reactor.send(task.id);
                }
            }
        }

        // Sleep briefly to prevent our mock loop from thrashing CPU
        thread::sleep(Duration::from_millis(10));
    }
}
