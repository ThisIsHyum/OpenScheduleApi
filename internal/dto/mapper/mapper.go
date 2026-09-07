package mapper

import (
	"cmp"
	"slices"
	"time"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/dto"
)

func NewSchedules(lessons []domain.Lesson, replaces []domain.Replace, calls []domain.Call) []dto.ScheduleResponse {
	if len(lessons) == 0 && len(replaces) == 0 {
		return nil
	}

	mapReplaces := replacesToDto(replaces)

	mapCalls := make(map[time.Weekday]map[uint]domain.Call)

	for _, call := range calls {
		if mapCalls[call.Weekday] == nil {
			mapCalls[call.Weekday] = make(map[uint]domain.Call)
		}
		mapCalls[call.Weekday][call.Order] = call
	}

	lessonResponses := lessonsToDto(lessons, mapReplaces, mapCalls)

	for groupId, groupReplaces := range mapReplaces {
		for date, dateReplaces := range groupReplaces {
			for order, replace := range dateReplaces {
				lessonResponses[groupId][date] = append(lessonResponses[groupId][date],
					newScheduleLesson(
						domain.Lesson{Order: order, Date: date}, &replace, mapCalls),
				)
			}
		}
	}
	scheduleResponses := []dto.ScheduleResponse{}
	for groupID, groupLessonResps := range lessonResponses {
		for date, resps := range groupLessonResps {
			scheduleResponses = append(scheduleResponses, dto.ScheduleResponse{
				GroupID: groupID, Date: date,
				Lessons: resps,
			})
		}

	}

	slices.SortFunc(scheduleResponses, func(a, b dto.ScheduleResponse) int {
		if result := a.Date.Compare(b.Date); result != 0 {
			return result
		}
		return cmp.Compare(a.GroupID, b.GroupID)
	})
	return scheduleResponses
}

func newScheduleLesson(lesson domain.Lesson, replace *dto.ScheduleReplaceResponse, mapCalls map[time.Weekday]map[uint]domain.Call) dto.ScheduleLessonResponse {
	return dto.ScheduleLessonResponse{
		Title:     lesson.Title,
		Cabinet:   lesson.Cabinet,
		Teacher:   lesson.Teacher,
		Order:     lesson.Order,
		Replace:   replace,
		StartTime: dto.HourMinute(mapCalls[lesson.Date.Weekday()][lesson.Order].Begins),
		EndTime:   dto.HourMinute(mapCalls[lesson.Date.Weekday()][lesson.Order].Ends),
	}
}

func replacesToDto(replaces []domain.Replace) map[uint]map[time.Time]map[uint]dto.ScheduleReplaceResponse {
	mapReplaces := make(map[uint]map[time.Time]map[uint]dto.ScheduleReplaceResponse)
	for _, replace := range replaces {
		if mapReplaces[replace.StudentGroupID] == nil {
			mapReplaces[replace.StudentGroupID] =
				make(map[time.Time]map[uint]dto.ScheduleReplaceResponse)
		}
		if mapReplaces[replace.StudentGroupID][replace.Date] == nil {
			mapReplaces[replace.StudentGroupID][replace.Date] =
				make(map[uint]dto.ScheduleReplaceResponse)
		}
		mapReplaces[replace.StudentGroupID][replace.Date][replace.Order] =
			dto.ScheduleReplaceResponse{
				Title:   replace.Title,
				Cabinet: replace.Cabinet,
				Teacher: replace.Teacher,
			}
	}
	return mapReplaces
}

func lessonsToDto(lessons []domain.Lesson,
	mapReplaces map[uint]map[time.Time]map[uint]dto.ScheduleReplaceResponse,
	mapCalls map[time.Weekday]map[uint]domain.Call,
) map[uint]map[time.Time][]dto.ScheduleLessonResponse {
	mapLessons := make(map[uint]map[time.Time][]dto.ScheduleLessonResponse)
	for _, lesson := range lessons {

		if mapLessons[lesson.StudentGroupID] == nil {
			mapLessons[lesson.StudentGroupID] =
				make(map[time.Time][]dto.ScheduleLessonResponse)
		}
		if mapLessons[lesson.StudentGroupID][lesson.Date] == nil {
			mapLessons[lesson.StudentGroupID][lesson.Date] =
				make([]dto.ScheduleLessonResponse, 0)
		}

		var replace *dto.ScheduleReplaceResponse
		if groupReplaces, ok := mapReplaces[lesson.StudentGroupID]; ok {
			if dateReplaces, ok := groupReplaces[lesson.Date]; ok {
				if r, ok := dateReplaces[lesson.Order]; ok {
					replace = &r
					delete(dateReplaces, lesson.Order)
				}
			}
		}
		mapLessons[lesson.StudentGroupID][lesson.Date] = append(
			mapLessons[lesson.StudentGroupID][lesson.Date], newScheduleLesson(
				lesson, replace, mapCalls,
			))
	}
	return mapLessons
}
